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
require "agama/config"
require "agama/storage/configs"
require "agama/storage/device_settings"
require "agama/storage/proposal"
require "agama/storage/proposal_settings"
require "y2storage"
require "y2storage/refinements"

using Y2Storage::Refinements::SizeCasts

def root_partition(size)
  fs_type_config = Agama::Storage::Configs::FilesystemType.new.tap do |t|
    t.fs_type = Y2Storage::Filesystems::Type::BTRFS
  end

  filesystem_config = Agama::Storage::Configs::Filesystem.new.tap do |f|
    f.type = fs_type_config
    f.path = "/"
  end

  size_config = Agama::Storage::Configs::Size.new.tap do |s|
    s.default = false
    s.min = size
    s.max = size
  end

  Agama::Storage::Configs::Partition.new.tap do |p|
    p.filesystem = filesystem_config
    p.size = size_config
  end
end

def drive(partitions)
  Agama::Storage::Configs::Drive.new.tap do |d|
    d.partitions = partitions
  end
end

describe Agama::Storage::Proposal do
  include Agama::RSpec::StorageHelpers

  subject(:proposal) { described_class.new(storage_system, logger: logger) }

  let(:logger) { Logger.new($stdout, level: :warn) }

  let(:storage_system) { Agama::Storage::System.new }

  let(:product_config) { Agama::Config.new }

  let(:bootloader_config) { Agama::Storage::BootloaderConfig.new }

  before do
    mock_storage(devicegraph: "empty-hd-50GiB.yaml")
  end

  let(:achivable_config) do
    Agama::Storage::Config.new.tap do |config|
      root = root_partition(Y2Storage::DiskSize.GiB(10))
      drive = drive([root])
      config.drives = [drive]

      # Configs cannot be solved if the system is not probed (see "check early proposal").
      if Y2Storage::StorageManager.instance.probed?
        solve_configs(config, bootloader_config, storage_system, product_config)
      end
    end
  end

  let(:impossible_config) do
    Agama::Storage::Config.new.tap do |config|
      root = root_partition(Y2Storage::DiskSize.GiB(100))
      drive = drive([root])
      config.drives = [drive]

      # Configs cannot be solved if the system is not probed (see "check early proposal").
      if Y2Storage::StorageManager.instance.probed?
        solve_configs(config, bootloader_config, storage_system, product_config)
      end
    end
  end

  describe "#success?" do
    it "returns false if no calculate has been called yet" do
      expect(subject.success?).to eq(false)
    end

    context "if a proposal was already calculated" do
      before do
        subject.calculate_agama(product_config, config, bootloader_config)
      end

      context "and the proposal was successful" do
        let(:config) { achivable_config }

        it "returns true" do
          expect(subject.success?).to eq(true)
        end
      end

      context "and the proposal failed" do
        let(:config) { impossible_config }

        it "returns false" do
          expect(subject.success?).to eq(false)
        end
      end
    end
  end

  shared_examples "check proposal return" do |action, achivable_settings, impossible_settings|
    it "returns whether the proposal was successful" do
      achivable = send(achivable_settings)
      result = subject.public_send(action, product_config, achivable, bootloader_config)
      expect(result).to eq(true)

      impossible = send(impossible_settings)
      result = subject.public_send(action, product_config, impossible, bootloader_config)
      expect(result).to eq(false)
    end
  end

  shared_examples "check early proposal" do |action, settings|
    context "if the system has not been probed yet" do
      before do
        allow(Y2Storage::StorageManager.instance).to receive(:probed?).and_return(false)
      end

      it "does not calculate a proposal" do
        subject.public_send(action, product_config, send(settings), bootloader_config)
        expect(Y2Storage::StorageManager.instance.proposal).to be_nil
      end

      it "returns false" do
        result = subject.public_send(action, product_config, send(settings), bootloader_config)
        expect(result).to eq(false)
      end
    end
  end

  describe "#reset" do
    before do
      subject.calculate_agama(product_config, achivable_config, bootloader_config)
    end

    it "forgets the calculated proposal" do
      expect(subject.success?).to eq(true)

      subject.reset

      expect(subject.calculated?).to eq(false)
      expect(subject.success?).to eq(false)
      expect(subject.actions).to eq([])
      expect(subject.issues).to eq([])
    end

    it "restores the staging devicegraph to the probed one" do
      manager = Y2Storage::StorageManager.instance
      expect(manager.staging).to_not eq(manager.probed)

      subject.reset

      probed_sids = manager.probed.devices.map(&:sid)
      expect(manager.staging.devices.map(&:sid)).to contain_exactly(*probed_sids)
    end
  end

  describe "#calculate_agama" do
    it "calculates a proposal with the agama strategy and with the given config" do
      expect(Y2Storage::StorageManager.instance.proposal).to be_nil

      subject.calculate_agama(product_config, achivable_config, bootloader_config)

      expect(Y2Storage::StorageManager.instance.proposal).to be_a(Y2Storage::AgamaProposal)
    end

    include_examples "check proposal return",
      :calculate_agama, :achivable_config, :impossible_config

    include_examples "check early proposal", :calculate_agama, :achivable_config
  end

  describe "#calculate_autoyast" do
    let(:achivable_settings) do
      [
        {
          partitions: [
            {
              mount: "/",
              size:  "10 GiB"
            }
          ]
        }
      ]
    end

    let(:impossible_settings) do
      [
        {
          device:     "/dev/sdb",
          partitions: [
            {
              mount: "/",
              size:  "10 GiB"
            }
          ]
        }
      ]
    end

    it "calculates a proposal with the autoyast strategy and with the given settings" do
      expect(Y2Storage::StorageManager.instance.proposal).to be_nil

      subject.calculate_autoyast(product_config, achivable_settings, bootloader_config)
      expect(Y2Storage::StorageManager.instance.proposal).to be_a(Y2Storage::AutoinstProposal)
    end

    include_examples "check proposal return",
      :calculate_autoyast, :achivable_settings, :impossible_settings

    include_examples "check early proposal", :calculate_autoyast, :achivable_settings
  end

  describe "#actions" do
    it "returns an empty list if calculate has not been called yet" do
      expect(subject.actions).to eq([])
    end

    context "if the proposal failed" do
      before do
        subject.calculate_agama(product_config, impossible_config, bootloader_config)
      end

      it "returns an empty list" do
        expect(subject.actions).to eq([])
      end
    end

    context "if the proposal was successful" do
      before do
        subject.calculate_agama(product_config, achivable_config, bootloader_config)
      end

      it "returns the actions from the actiongraph" do
        expect(proposal.actions).to include(
          an_object_having_attributes(text: /Create partition \/dev\/sda2/)
        )
      end
    end
  end

  describe "#issues" do
    it "returns an empty list if calculate has not been called yet" do
      expect(subject.issues).to eq([])
    end

    it "returns an empty list if the current proposal is successful" do
      subject.calculate_agama(product_config, achivable_config, bootloader_config)

      expect(subject.issues).to eq([])
    end

    context "if the current proposal is failed" do
      let(:config) { impossible_config }

      it "includes an error" do
        subject.calculate_agama(product_config, config, bootloader_config)

        expect(subject.issues).to include(
          an_object_having_attributes(description: /Cannot calculate/)
        )
      end
    end
  end

  describe "#guided?" do
    context "if no proposal has been calculated yet" do
      it "returns false" do
        expect(subject.calculated?).to eq(false)
        expect(subject.guided?).to eq(false)
      end
    end

    context "if the proposal was calculated with any other strategy" do
      before do
        subject.calculate_agama(product_config, achivable_config, bootloader_config)
      end

      it "returns false" do
        expect(subject.guided?).to eq(false)
      end
    end
  end
end
