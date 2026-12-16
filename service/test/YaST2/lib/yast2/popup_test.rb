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

require_relative "../../../test_helper"
require "yast2/popup"

describe Yast2::Popup do
  subject { Yast2::Popup }

  describe ".show" do
    it "logs the popup message" do
      expect(subject.log).to receive(:info).with(/Popup.*hello/)
      subject.show("hello")
    end

    it "returns :ok for :ok buttons" do
      expect(subject.show("test", buttons: :ok)).to eq(:ok)
    end

    it "returns :yes or :no for :yes_no buttons" do
      expect(subject.show("test", buttons: :yes_no)).to eq(:yes)
      expect(subject.show("test", buttons: :yes_no, focus: :no)).to eq(:no)
    end

    it "returns :continue or :cancel for :continue_cancel buttons" do
      expect(subject.show("test", buttons: :continue_cancel)).to eq(:continue)
      expect(subject.show("test", buttons: :continue_cancel, focus: :cancel)).to eq(:cancel)
    end

    it "returns first button key or focus for hash buttons" do
      expect(subject.show("test", buttons: { retry: "Retry", abort: "Abort" })).to eq(:retry)
      expect(subject.show("test", buttons: { retry: "Retry", abort: "Abort" }, focus: :abort)).to eq(:abort)
    end
  end
end
