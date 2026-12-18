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
# To contact SUSE LLC about this file by physical or electronic mail, you may
# find current contact information at www.suse.com.

require_relative "../../../../test_helper"
require "y2network/autoinst_profile/udev_rules_section"

describe Y2Network::AutoinstProfile::UdevRulesSection do
  subject(:section) { described_class.new }

  describe ".new_from_hashes" do
    let(:hash) do
      [
        { "name" => "eth0", "rule" => "ATTR{address}", "value" => "00:30:6E:08:EC:80" },
        { "name" => "eth1", "rule" => "KERNELS", "value" => "0000:00:19.0" }
      ]
    end

    it "returns one udev rule section for each entry" do
      section = described_class.new_from_hashes(hash)
      expect(section.udev_rules.size).to eq(2)
      expect(section.udev_rules).to all(be_a(Y2Network::AutoinstProfile::UdevRuleSection))
    end

    it "initializes each rule section with the corresponding values" do
      section = described_class.new_from_hashes(hash)
      rule0 = section.udev_rules.first
      expect(rule0.name).to eq("eth0")
      expect(rule0.rule).to eq("ATTR{address}")
      expect(rule0.value).to eq("00:30:6E:08:EC:80")
    end

    context "when no rules are defined" do
      let(:hash) { [] }

      it "returns an empty list" do
        section = described_class.new_from_hashes(hash)
        expect(section.udev_rules).to eq([])
      end
    end
  end

  describe "#section_name" do
    it "returns 'net-udev'" do
      expect(section.section_name).to eq("net-udev")
    end
  end
end
