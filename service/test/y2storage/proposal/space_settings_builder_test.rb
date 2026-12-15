# frozen_string_literal: true

# Copyright (c) [2026] SUSE LLC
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
# To contact SUSE LLC about this software or products, please contact SUSE
# LLC at www.suse.com.

require_relative "../../test_helper"
require "agama/storage/config"
require "agama/storage/configs/partition"
require "agama/storage/configs/size"
require "y2storage"
require "y2storage/proposal/space_settings_builder"

describe Y2Storage::Proposal::SpaceSettingsBuilder do
  using Y2Storage::Refinements::SizeCasts

  subject(:builder) { described_class.new(config) }

  let(:config) do
    instance_double(Agama::Storage::Config, partitions: partitions, logical_volumes: [])
  end

  let(:partitions) { [partition_config(device)] }

  let(:logger) { instance_double(Logger, info: nil) }

  let(:descendants) { [instance_double(Y2Storage::Filesystems::Base)] }

  let(:encryption) { nil }

  let(:device) do
    instance_double(
      Y2Storage::Partition,
      name: "/dev/vda1", size: 10.GiB, descendants: descendants, encryption: encryption
    )
  end

  let(:size) { [0.KiB, 5.GiB] }

  # @param device [Y2Storage::Partition]
  def partition_config(device)
    size_config = instance_double(
      Agama::Storage::Configs::Size, min: size.first, max: size.last
    )

    instance_double(
      Agama::Storage::Configs::Partition,
      found_device: device, size: size_config, delete?: false, delete_if_needed?: false
    )
  end

  before do
    allow(builder).to receive(:log).and_return(logger)
  end

  describe "#space_settings" do
    let(:actions) { builder.space_settings.actions }

    context "if the device has content" do
      it "generates a resize action" do
        expect(actions.size).to eq(1)
        expect(actions.first).to be_a(Y2Storage::SpaceActions::Resize)
        expect(actions.first.device).to eq("/dev/vda1")
      end

      it "does not log anything" do
        expect(logger).to_not receive(:info)
        actions
      end
    end

    context "if the device has no content" do
      let(:descendants) { [] }

      it "does not generate a resize action" do
        expect(actions).to be_empty
      end

      it "logs that the device is skipped" do
        expect(logger).to receive(:info).with(/Skip resizing \/dev\/vda1: no content/)
        actions
      end

      context "and the config only wants to grow the device" do
        let(:size) { [20.GiB, 30.GiB] }

        it "does not generate a resize action" do
          expect(actions).to be_empty
        end
      end
    end

    context "if the device only has an encryption layer" do
      let(:descendants) { [] }

      let(:encryption) do
        instance_double(Y2Storage::Encryption, descendants: [])
      end

      it "does not generate a resize action" do
        expect(actions).to be_empty
      end
    end

    context "if the device has an encryption layer with content" do
      let(:descendants) { [] }

      let(:encryption) do
        instance_double(Y2Storage::Encryption, descendants: descendants_of_encryption)
      end

      let(:descendants_of_encryption) { [instance_double(Y2Storage::Filesystems::Base)] }

      it "generates a resize action" do
        expect(actions.map(&:device)).to eq(["/dev/vda1"])
      end
    end

    context "if there are several devices and only some of them have content" do
      let(:empty) do
        instance_double(
          Y2Storage::Partition,
          name: "/dev/vda2", size: 10.GiB, descendants: [], encryption: nil
        )
      end

      let(:partitions) { [partition_config(device), partition_config(empty)] }

      it "only generates resize actions for the devices with content" do
        expect(actions.map(&:device)).to eq(["/dev/vda1"])
      end
    end
  end
end
