# frozen_string_literal: true

# Copyright (c) [2024-2026] SUSE LLC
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

require "agama/storage/bootloader_config"

describe Agama::Storage::BootloaderConfig do
  subject(:config) { described_class.new }

  describe "#==" do
    let(:other) { described_class.new }

    it "returns true if both configs have the same values" do
      expect(config == other).to eq(true)
    end

    it "returns false if any value is different" do
      other.type = Y2Storage::BootloaderType::GRUB2
      expect(config == other).to eq(false)
    end

    it "does not compare the keys to export" do
      config.type = Y2Storage::BootloaderType::GRUB2
      other.load_json({ type: "grub2" })
      expect(config.keys_to_export).to_not eq(other.keys_to_export)
      expect(config == other).to eq(true)
    end

    it "returns false for other kind of objects" do
      expect(config == {}).to eq(false)
    end
  end

  describe "#to_json" do
    before do
      config.load_json({ stopOnBootMenu: true })
    end

    it "serializes its content with keys as camelCase" do
      expect(config.to_json).to eq({ stopOnBootMenu: true })
    end

    it "can serialize in a way that #load_json can restore it" do
      config.stop_on_boot_menu = false
      json = config.to_json
      config.stop_on_boot_menu = true
      config.load_json(json)
      expect(config.stop_on_boot_menu).to eq false
    end

    it "exports only what was previously set" do
      expect(config.to_json).to eq({ stopOnBootMenu: true })
      config.load_json({ timeout: 10, extraKernelParams: "verbose" })
      expect(config.to_json).to eq({ timeout: 10, extraKernelParams: "verbose" })
    end

    it "exports type when set" do
      config.load_json({ type: "systemd-boot" })
      expect(config.to_json).to eq({ type: "systemd-boot" })
    end
  end

  describe "#load_json" do
    it "loads config from given json" do
      content = { stopOnBootMenu: true, updateNvram: true, type: "systemd-boot" }
      config.load_json(content)
      expect(config.stop_on_boot_menu).to eq true
      expect(config.update_nvram).to eq true
      expect(config.type).to eq Y2Storage::BootloaderType::SYSTEMD_BOOT
    end

    it "remembers which keys are set" do
      content = { timeout: 10, type: "grub2" }
      config.load_json(content)
      expect(config.keys_to_export).to eq([:type, :timeout])
    end
  end
end
