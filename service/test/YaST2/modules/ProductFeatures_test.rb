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

require_relative "../../test_helper"

Yast.import "ProductFeatures"

describe Yast::ProductFeatures do
  subject { Yast::ProductFeatures }

  before(:context) do
    @original_product_features = Yast::ProductFeatures.Export
  end

  after(:context) do
    Yast::ProductFeatures.Import(@original_product_features)
  end

  context "With simple features" do
    let(:simple_features) do
      {
        "globals" => {
          "enable_true"  => true,
          "enable_false" => false,
          "enable_yes"   => "yes",
          "enable_no"    => "no",
          "enable_xy"    => "xy",
          "enable_empty" => ""
        }
      }
    end

    before do
      subject.Import(simple_features)
    end

    after do
      subject.InitFeatures(true)
    end

    describe ".GetBooleanFeature" do
      it "gets simple boolean values" do
        expect(subject.GetBooleanFeature("globals", "enable_true")).to be true
        expect(subject.GetBooleanFeature("globals", "enable_false")).to be false
      end

      it "understands 'yes'" do
        expect(subject.GetBooleanFeature("globals", "enable_yes")).to be true
      end

      it "falls back to 'false' for arbitrary texts" do
        expect(subject.GetBooleanFeature("globals", "enable_xy")).to be false
      end

      it "falls back to 'false' for empty strings" do
        expect(subject.GetBooleanFeature("globals", "enable_empty")).to be false
      end

      it "falls back to 'false' for missing values" do
        expect(subject.GetBooleanFeature("globals", "enable_missing")).to be false
      end
    end
  end

  describe "#GetFeature" do
    it "initializes feature if needed" do
      expect(subject).to receive(:InitIfNeeded)

      subject.GetFeature("globals", "boot_timeout")
    end

    it "returns the default value" do
      expect(subject.GetFeature("globals", "boot_timeout")).to eq(8)
    end
  end

  describe "#InitIfNeeded" do
    it "ensures that features are initialized" do
      expect(subject).to receive(:InitFeatures).with(false)

      subject.InitIfNeeded
    end
  end

  describe ".GetIntegerFeature" do
    it "returns the integer value" do
      expect(subject.GetIntegerFeature("globals", "boot_timeout")).to eq(8)
    end
  end

  describe ".GetStringFeature" do
    it "returns boolean as 'yes' or 'no'" do
      expect(subject.GetStringFeature("globals", "disable_os_prober")).to eq("no")
    end
  end

  describe ".GetSection" do
    it "returns the whole section map" do
      section = subject.GetSection("partitioning")
      expect(section).to include("use_flexible_partitioning" => false)
    end
  end
end
