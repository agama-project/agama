# frozen_string_literal: true

# Copyright (c) [2022-2026] SUSE LLC
#
# All Rights Reserved.
#
# This program is free software; you can redistribute it and/or modify it
# under the terms of version 2 of the GNU General Public License as published
# by the Free Software Foundation.
#
# This program is distributed in the hope that it will be useful, but WITHOUT
# ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or
# FITNESS FOR A PARTICULAR PURPOSE.  See the GNU General Public License for
# more details.
#
# You should have received a copy of the GNU General Public License along
# with this program; if not, contact SUSE LLC.
#
# To contact SUSE LLC about this file by physical or electronic mail, you may
# find current contact information at www.suse.com.

require_relative "../../test_helper"
require_relative "storage_helpers"
require "agama/http/clients/questions"
require "agama/config"
require "agama/http"
require "agama/issue"
require "agama/storage/iscsi/manager"
require "agama/storage/manager"
require "agama/storage/proposal"
require "agama/storage/proposal_settings"
require "agama/storage/volume"
require "agama/dbus"
require "y2storage/issue"
require "y2storage/luks"
require "y2storage/clients/finish"
require "y2iscsi_client/finish_client"
require "yast2/fs_snapshot"
require "yaml"

Yast.import "Installation"

describe Agama::Storage::Manager do
  include Agama::RSpec::StorageHelpers

  subject(:storage) { described_class.new(logger: logger) }

  let(:logger) { Logger.new($stdout, level: :warn) }
  let(:config_path) do
    File.join(FIXTURES_PATH, "root_dir", "etc", "agama.yaml")
  end
  let(:config) { Agama::Config.new(YAML.load_file(config_path)) }
  let(:tmp_dir) { Dir.mktmpdir }

  before do
    mock_storage(devicegraph: scenario)
    allow(Agama::Storage::Proposal).to receive(:new).and_return(proposal)
    allow(Agama::HTTP::Clients::Questions).to receive(:new).and_return(questions_client)
    allow(Bootloader::FinishClient).to receive(:new).and_return(bootloader_finish)
    # mock writting config as proposal call can do storage probing, which fails in CI
    allow_any_instance_of(Agama::Storage::BootloaderManager).to receive(:write_config)
    allow(Yast::Installation).to receive(:destdir).and_return(File.join(tmp_dir, "mnt"))
    stub_const("Agama::Storage::Finisher::CopyLogsStep::SCRIPTS_DIR",
      File.join(tmp_dir, "run", "agama", "scripts"))
  end

  after do
    FileUtils.remove_entry(tmp_dir)
  end

  let(:y2storage_manager) { Y2Storage::StorageManager.instance }
  let(:proposal) { Agama::Storage::Proposal.new(Agama::Storage::System.new, logger: logger) }
  let(:questions_client) { instance_double(Agama::HTTP::Clients::Questions) }
  let(:bootloader_finish) { instance_double(Bootloader::FinishClient, write: nil) }
  let(:scenario) { "empty-hd-50GiB.yaml" }

  describe "#activate" do
    before do
      allow(y2storage_manager).to receive(:activate)
    end

    it "activates devices managed by Y2Storage" do
      expect(y2storage_manager).to receive(:activate) do |callbacks|
        expect(callbacks).to be_a(Agama::Storage::Callbacks::Activate)
      end
      storage.activate
    end

    it "does not reset information from previous activation" do
      expect(Y2Storage::Luks).to_not receive(:reset_activation_infos)
      storage.activate
    end
  end

  describe "#reset_activation" do
    it "resets information from previous activation" do
      expect(Y2Storage::Luks).to receive(:reset_activation_infos)
      storage.reset_activation
    end
  end

  describe "#probe" do
    before do
      allow(proposal).to receive(:calculate_agama).and_return(true)
      allow(proposal).to receive(:success?).and_return(true)
    end

    let(:iscsi) { Agama::Storage::ISCSI::Manager.new }

    it "probes the storage devices" do
      expect(y2storage_manager).to receive(:probe)
      storage.probe
    end
  end

  describe "#system_issues" do
    before do
      allow(y2storage_manager).to receive(:raw_probed).and_return(raw_devicegraph)
      allow(storage.storage_system).to receive(:candidate_devices).and_return(devices)
    end

    let(:raw_devicegraph) do
      instance_double(Y2Storage::Devicegraph, probing_issues: probing_issues)
    end

    let(:devices) { [disk1, disk2] }

    let(:disk1) { instance_double(Y2Storage::Disk, name: "/dev/vda") }
    let(:disk2) { instance_double(Y2Storage::Disk, name: "/dev/vdb") }

    let(:probing_issues) { [Y2Storage::Issue.new("probing issue")] }

    it "includes the probing issues" do
      expect(storage.system_issues).to include(
        an_object_having_attributes(description: /probing issue/)
      )
    end

    context "if there are available devices" do
      let(:devices) { [disk1] }

      it "does not include an issue for available devices" do
        expect(storage.system_issues).to_not include(
          an_object_having_attributes(description: /no suitable device/)
        )
      end
    end

    context "if there are not available devices" do
      let(:devices) { [] }

      it "includes an issue for available devices" do
        expect(storage.system_issues).to include(
          an_object_having_attributes(description: /no suitable device/)
        )
      end
    end
  end

  describe "#configure" do
    before { storage.update_product_config(product_config) }

    let(:product_config) do
      Agama::Config.new(
        {
          "storage" => {
            "volumes"          => ["/"],
            "volume_templates" => [{ "mount_path" => "/" }]
          }
        }
      )
    end

    let(:config_json) do
      {
        storage: {
          drives: [{ search: "/dev/sda", partitions: [{ filesystem: { path: "/" } }] }]
        }
      }
    end

    it "solves the bootloader config" do
      storage.configure(config_json)
      expect(storage.bootloader.solved_config.type).to eq(Y2Storage::BootloaderType::GRUB2)
    end

    it "does not solve the bootloader config again if it is already solved" do
      storage.configure(config_json)
      expect(storage.bootloader).to_not receive(:solve)
      storage.configure(config_json)
    end

    context "if no config is given" do
      it "calculates a proposal using a default config" do
        expect(proposal).to receive(:calculate_agama).once.and_call_original

        expect(storage.configure).to eq(true)
        expect(storage.source_config_json).to be_nil
        expect(storage.config_json).to include(:storage)
        expect(storage.solved_config).to be_a(Agama::Storage::Config)
      end

      context "and there are several candidate devices" do
        before do
          mock_storage(devicegraph: "empty-hd-50GiB.yaml")
          allow(storage.storage_system).to receive(:candidate_devices)
          allow(storage.storage_system).to receive(:candidate_md_raids).and_return([])
          allow(storage.storage_system).to receive(:candidate_drives).and_return(drives)
        end

        let(:drives) { Array.new(7) { |i| drive_double("/dev/sd#{i}") } }

        let(:generated) do
          { drives: [{ search: "/dev/sda", partitions: [{ filesystem: { path: "/" } }] }] }
        end

        before do
          generator = instance_double(Agama::Storage::ConfigJSONGenerator, generate: generated)
          allow(Agama::Storage::ConfigJSONGenerator).to receive(:new).and_return(generator)
        end

        def drive_double(name)
          instance_double(Y2Storage::Disk, name: name, boss?: false, usb?: false, is?: false)
        end

        it "tries at most 5 configs and repeats the first one if all fail" do
          allow(proposal).to receive(:success?).and_return(false)
          expect(proposal).to receive(:calculate_agama).exactly(6).times

          expect(storage.configure).to eq(false)
          expect(Agama::Storage::ConfigJSONGenerator).to have_received(:new).exactly(5).times
        end

        it "stops at the first config that works" do
          allow(proposal).to receive(:success?).and_return(false, false, true)
          expect(proposal).to receive(:calculate_agama).exactly(3).times

          expect(storage.configure).to eq(true)
        end
      end
    end

    context "if a config is given" do
      it "calculates a proposal using the given config" do
        expect(proposal).to receive(:calculate_agama).once.and_call_original

        expect(storage.configure(config_json)).to eq(true)
        expect(storage.source_config_json).to eq(config_json)
        expect(storage.config_json).to eq(config_json)
      end

      it "solves the config" do
        storage.configure(config_json)

        expect(storage.solved_config).to be_a(Agama::Storage::Config)
        expect(storage.solved_config.drives.first.found_device.name).to eq("/dev/sda")
        expect(storage.issues).to eq([])
      end

      context "and the proposal cannot be calculated" do
        let(:config_json) do
          {
            storage: {
              drives: [
                {
                  search:     "/dev/sda",
                  partitions: [{ filesystem: { path: "/" }, size: "100 GiB" }]
                }
              ]
            }
          }
        end

        it "returns false and keeps the used config" do
          expect(storage.configure(config_json)).to eq(false)
          expect(storage.config_json).to eq(config_json)
          expect(storage.solved_config).to be_a(Agama::Storage::Config)
          expect(storage.issues).to include(
            an_object_having_attributes(description: /Cannot calculate a valid storage setup/)
          )
        end
      end

      context "and the config has issues" do
        let(:config_json) { { storage: { drives: [{ alias: "a" }, { alias: "a" }] } } }

        it "does not calculate the proposal" do
          expect(proposal).to_not receive(:calculate_agama)
          expect(proposal).to receive(:reset)

          expect(storage.configure(config_json)).to eq(false)
        end

        it "keeps the solved config and the used config" do
          storage.configure(config_json)

          expect(storage.config_json).to eq(config_json)
          expect(storage.solved_config).to be_a(Agama::Storage::Config)
        end

        it "includes the config issues" do
          storage.configure(config_json)

          expect(storage.issues).to include(
            an_object_having_attributes(description: /Mandatory drive not found/)
          )
        end
      end

      context "and the bootloader config has issues" do
        before do
          allow(Bootloader::Systeminfo).to receive(:efi?).and_return(false)
          storage.bootloader.config.type = Y2Storage::BootloaderType::SYSTEMD_BOOT
        end

        it "does not calculate the proposal" do
          expect(proposal).to_not receive(:calculate_agama)

          expect(storage.configure(config_json)).to eq(false)
        end

        it "includes the bootloader issues" do
          storage.configure(config_json)

          expect(storage.bootloader.issues).to_not be_empty
          expect(storage.issues).to include(*storage.bootloader.issues)
        end
      end
    end

    context "if an AutoYaST config is given" do
      let(:config_json) do
        { legacyAutoyastStorage: [{ partitions: [{ mount: "/", size: "10 GiB" }] }] }
      end

      it "calculates an AutoYaST proposal" do
        expect(proposal).to receive(:calculate_autoyast)
          .with(storage.product_config, config_json[:legacyAutoyastStorage], anything)

        storage.configure(config_json)
        expect(storage.config_json).to eq(config_json)
      end

      it "does not solve the config" do
        allow(proposal).to receive(:calculate_autoyast)
        storage.configure(config_json)

        expect(storage.solved_config).to be_nil
        expect(storage.issues).to eq([])
      end
    end

    context "if the config is not valid" do
      it "raises an error" do
        expect { storage.configure({ foo: {} }) }.to raise_error(/Invalid JSON/)
      end
    end

    it "adds the proposal issues" do
      allow(proposal).to receive(:issues).and_return([Agama::Issue.new("proposal issue")])
      storage.configure(config_json)

      expect(storage.issues).to include(
        an_object_having_attributes(description: /proposal issue/)
      )
    end
  end

  describe "#model_json" do
    context "if storage has not been configured yet" do
      it "returns nil" do
        expect(storage.model_json).to be_nil
      end
    end

    context "if an AutoYaST config has been used" do
      before do
        storage.configure(autoyast_json)
      end

      let(:autoyast_json) do
        {
          legacyAutoyastStorage: [
            { device: "/dev/vda" }
          ]
        }
      end

      it "returns nil" do
        expect(storage.model_json).to be_nil
      end
    end

    context "if an Agama config has been used" do
      before do
        storage.configure(config_json)
      end

      context "and the model does not support the config" do
        let(:config_json) do
          {
            storage: {
              drives: [
                {
                  partitions: [
                    {
                      encryption: { luks1: { password: "12345" } }
                    }
                  ]
                }
              ]
            }
          }
        end

        it "returns nil" do
          expect(storage.model_json).to be_nil
        end
      end

      context "and the config has errors" do
        let(:config_json) do
          {
            storage: {
              drives: [
                { search: "unknown" }
              ]
            }
          }
        end

        it "returns the config model" do
          expect(storage.model_json).to eq(
            {
              boot:         {
                configure:  true,
                device:     {
                  default: true
                },
                bootloader: "grub2"
              },
              drives:       [
                {
                  name:        "unknown",
                  spacePolicy: "keep",
                  partitions:  []
                }
              ],
              mdRaids:      [],
              volumeGroups: []
            }
          )
        end
      end

      context "and the config has not errors" do
        let(:config_json) do
          {
            storage: {
              drives: [
                {
                  alias:      "root",
                  partitions: [
                    {
                      filesystem: { path: "/" },
                      encryption: {
                        luks1: { password: "12345" }
                      }
                    }
                  ]
                }
              ]
            }
          }
        end

        it "returns the config model" do
          expect(storage.model_json).to eq(
            {
              boot:         {
                configure:  true,
                device:     {
                  default: true,
                  name:    "/dev/sda"
                },
                bootloader: "grub2"
              },
              encryption:   {
                password: "12345",
                tpm:      false
              },
              drives:       [
                {
                  name:        "/dev/sda",
                  spacePolicy: "keep",
                  partitions:  [
                    {
                      mountPath:      "/",
                      filesystem:     {
                        reuse:   false,
                        default: true,
                        type:    "ext4"
                      },
                      size:           {
                        default: true,
                        min:     0
                      },
                      delete:         false,
                      deleteIfNeeded: false,
                      resize:         false,
                      resizeIfNeeded: false
                    }
                  ]
                }
              ],
              mdRaids:      [],
              volumeGroups: []
            }
          )
        end
      end
    end
  end

  describe "#solve_model" do
    let(:model) do
      {
        drives: [
          {
            name:       "/dev/sda",
            alias:      "sda",
            partitions: [
              { mountPath: "/" }
            ]
          }
        ]
      }
    end

    it "returns the solved model" do
      result = storage.solve_model(model)

      expect(result).to eq({
        boot:         {
          configure:  true,
          device:     {
            default: true,
            name:    "/dev/sda"
          },
          bootloader: "grub2"
        },
        drives:       [
          {
            name:        "/dev/sda",
            spacePolicy: "keep",
            partitions:  [
              {
                mountPath:      "/",
                filesystem:     {
                  reuse:   false,
                  default: true,
                  type:    "ext4"
                },
                size:           {
                  default: true,
                  min:     0
                },
                delete:         false,
                deleteIfNeeded: false,
                resize:         false,
                resizeIfNeeded: false
              }
            ]
          }
        ],
        mdRaids:      [],
        volumeGroups: []
      })
    end

    context "if the system has not been probed yet" do
      before do
        allow(Y2Storage::StorageManager.instance).to receive(:probed?).and_return(false)
      end

      it "returns nil" do
        result = storage.solve_model(model)
        expect(result).to be_nil
      end
    end
  end

  describe "#update_product_config" do
    it "sets the product config" do
      storage.update_product_config(config)
      expect(storage.product_config).to eq(config)
    end

    context "if the bootloader config was solved" do
      before { storage.bootloader.solve(storage.product_config) }

      it "discards the solved bootloader config if the product config changes" do
        storage.update_product_config(config)
        expect(storage.bootloader.solved_config).to be_nil
      end

      it "keeps the solved bootloader config if the product config does not change" do
        storage.update_product_config(Agama::Config.new)
        expect(storage.bootloader.solved_config).to_not be_nil
      end
    end
  end

  describe "#configure_bootloader" do
    it "solves the bootloader config if it is not solved yet" do
      allow(storage.bootloader).to receive(:configure)
      expect(storage.bootloader.solved_config).to be_nil

      storage.configure_bootloader

      expect(storage.bootloader.solved_config).to_not be_nil
      expect(storage.bootloader).to have_received(:configure)
    end
  end

  describe "#proposal_outdated?" do
    before do
      storage.update_product_config(product_config)
      storage.configure(config_json)
    end

    let(:product_config) do
      Agama::Config.new(
        { "storage" => { "volumes" => ["/"], "volume_templates" => [{ "mount_path" => "/" }] } }
      )
    end

    let(:config_json) do
      {
        storage: {
          drives: [{ search: "/dev/sda", partitions: [{ filesystem: { path: "/" } }] }]
        }
      }
    end

    it "returns false if nothing changed since the proposal was calculated" do
      expect(storage.proposal_outdated?).to eq(false)
    end

    it "returns true if storage was not configured yet" do
      expect(described_class.new(logger: logger).proposal_outdated?).to eq(true)
    end

    it "returns true if the product config changed" do
      storage.update_product_config(Agama::Config.new({ "storage" => { "volumes" => ["/"] } }))
      expect(storage.proposal_outdated?).to eq(true)
    end

    it "returns true if the bootloader config changed" do
      storage.update_bootloader_config({ type: "none" })
      expect(storage.proposal_outdated?).to eq(true)
    end

    it "returns false if the bootloader config changed but not the type" do
      storage.update_bootloader_config({ type: "grub2", timeout: 20 })
      expect(storage.proposal_outdated?).to eq(false)
    end

    it "returns false if the bootloader config was updated with the same values" do
      storage.update_bootloader_config({ type: "grub2" })
      expect(storage.proposal_outdated?).to eq(false)
    end

    it "returns false after configuring again" do
      storage.update_bootloader_config({ type: "none" })
      storage.configure(config_json)
      expect(storage.proposal_outdated?).to eq(false)
    end
  end

  describe "#configured?" do
    before do
      allow(subject).to receive(:product_config).and_return(product_config)
      allow(subject).to receive(:source_config_json).and_return(config_json)
    end

    let(:product_config) { Agama::Config.new(product_config_json) }

    let(:product_config_json) do
      {
        id: "SLES"
      }
    end

    let(:config_json) do
      {
        storage: {
          drives: []
        }
      }
    end

    context "if the product config and the config have not changed" do
      let(:new_product_config_json) { product_config_json.dup }
      let(:new_config_json) { config_json.dup }

      it "returns true" do
        result = subject.configured?(new_product_config_json, new_config_json)
        expect(result).to eq(true)
      end
    end

    context "if the product config has changed" do
      let(:new_product_config_json) { {} }
      let(:new_config_json) { config_json.dup }

      it "returns false" do
        result = subject.configured?(new_product_config_json, new_config_json)
        expect(result).to eq(false)
      end
    end

    context "if the config has changed" do
      let(:new_product_config_json) { product_config_json.dup }
      let(:new_config_json) { {} }

      it "returns false" do
        result = subject.configured?(new_product_config_json, new_config_json)
        expect(result).to eq(false)
      end
    end
  end

  describe "#install" do
    before do
      allow(Yast::WFM).to receive(:CallFunction).with("inst_prepdisk", [])
      allow(Y2Storage::Clients::InstPrepdisk).to receive(:new).and_return(client)
    end

    let(:client) { instance_double(Y2Storage::Clients::InstPrepdisk, run: nil) }

    it "runs the inst_prepdisk client" do
      expect(Y2Storage::Clients::InstPrepdisk).to receive(:new) do |params|
        expect(params[:commit_callbacks]).to be_a(Agama::Storage::Callbacks::Commit)
      end.and_return(client)

      expect(client).to receive(:run)

      storage.install
    end
  end

  describe "#packages" do
    before do
      allow(y2storage_manager).to receive(:staging).and_return(proposed_devicegraph)
      allow(proposal).to receive(:success?).and_return(proposal_success)
    end

    let(:proposed_devicegraph) do
      instance_double(Y2Storage::Devicegraph, used_features: used_features)
    end

    let(:used_features) do
      instance_double(
        Y2Storage::StorageFeaturesList,
        packages: [Y2Storage::Feature::Package.new("btrfsprogs"),
                   Y2Storage::Feature::Package.new("snapper")],
        any?:     false
      )
    end

    let(:proposal_success) { true }

    it "returns packages for storage features" do
      expect(storage.packages.map(&:name)).to include("btrfsprogs", "snapper")
    end

    context "if iSCSI was used" do
      before do
        allow(used_features).to receive(:any?).and_return(true)
      end

      it "includes the iSCSI packages" do
        expect(storage.packages.map(&:name)).to include("open-iscsi", "iscsiuio")
      end
    end

    context "if proposal was not successful" do
      let(:proposal_success) { false }

      it "returns an empty array" do
        expect(storage.packages).to eq([])
      end
    end
  end

  describe "#bootloader_packages" do
    let(:bootloader) { instance_double(Agama::Storage::BootloaderManager) }
    let(:bootloader_packages) { ["grub2", "grub2-x86_64-efi"] }

    before do
      allow(storage).to receive(:bootloader).and_return(bootloader)
      allow(bootloader).to receive(:packages).and_return(bootloader_packages)
    end

    it "returns packages required by the bootloader" do
      expect(storage.bootloader_packages.map(&:name)).to eq(bootloader_packages)
    end
  end

  describe "#proposal" do
    it "returns an instance of the Storage::Proposal class" do
      expect(storage.proposal).to be_a(Agama::Storage::Proposal)
    end
  end

  describe "#finish" do
    before do
      allow(File).to receive(:directory?).and_call_original
      allow(copy_files_class).to receive(:new).and_return(copy_files)
      allow(Yast::Execute).to receive(:on_target!)
      allow(Yast::Execute).to receive(:local)
      allow(Yast2::FsSnapshot).to receive(:configure_on_install?).and_return true
      allow(Yast2::FsSnapshot).to receive(:configure_snapper)
    end
    let(:copy_files_class) { Agama::Storage::Finisher::CopyFilesStep }
    let(:copy_files) { instance_double(copy_files_class, run?: true, run: true, label: "Copy") }

    let(:scenario) { "staging-plain-partitions.yaml" }

    it "copy needed files, installs the bootloader, sets up the snapshots, " \
       "symlink resolv.conf, runs the post-installation scripts and " \
       "unlink resolv.conf" do
      expect(copy_files).to receive(:run)
      expect(bootloader_finish).to receive(:write)
      expect_any_instance_of(Y2Storage::Clients::Finish).to receive(:write)
      expect_any_instance_of(Y2IscsiClient::FinishClient).to receive(:write)
      expect(Yast2::FsSnapshot).to receive(:configure_snapper)
      storage.finish
    end

    it "passes questions_client to the Finisher" do
      finisher = instance_double(Agama::Storage::Finisher, run: true)
      expect(Agama::Storage::Finisher).to receive(:new)
        .with(logger, anything, questions_client: questions_client)
        .and_return(finisher)
      expect(finisher).to receive(:run)
      storage.finish
    end
  end

  describe "#actions" do
    it "return an empty list if the system has not been probed yet" do
      expect(subject.actions).to eq([])
    end

    context "if the system was probed" do
      before do
        mock_storage(devicegraph: "partitioned_md.yml")

        subject.configure(config_json)
      end

      let(:config_json) do
        {
          storage: {
            drives: [
              {
                search:     "/dev/sdb",
                partitions: [
                  { search: "*", delete: true },
                  { filesystem: { path: "/" } }
                ]
              }
            ]
          }
        }
      end

      it "returns the list of actions" do
        expect(subject.actions).to include(
          an_object_having_attributes(text: /Create partition \/dev\/sdb1/)
        )
      end
    end
  end
end
