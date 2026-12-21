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
require "agama/storage/iscsi/adapter"
require "agama/storage/iscsi/node"

describe Agama::Storage::ISCSI::Adapter do
  subject { described_class.new(logger: Logger.new($stdout, level: :warn)) }

  let(:multipath) { instance_double(Agama::Storage::ISCSI::Multipath) }

  before do
    allow(Agama::Storage::ISCSI::Multipath).to receive(:new).and_return(multipath)
    allow(multipath).to receive(:register_target)
    allow(multipath).to receive(:register_all)
    allow(multipath).to receive(:unregister_target)
  end

  describe "#logout" do
    let(:node) do
      Agama::Storage::ISCSI::Node.new.tap { |n| n.target = "iqn.2018-06.de.suse:01" }
    end

    before do
      allow(Yast::IscsiClientLib).to receive(:currentRecord=)
      allow(Yast::IscsiClientLib).to receive(:deleteRecord).and_return(true)
    end

    it "unregisters the disks of the target before closing the session" do
      expect(multipath).to receive(:unregister_target).with("iqn.2018-06.de.suse:01").ordered
      expect(Yast::IscsiClientLib).to receive(:deleteRecord).ordered

      expect(subject.logout(node)).to eq(true)
    end
  end

  describe "#login" do
    let(:node) do
      Agama::Storage::ISCSI::Node.new.tap do |n|
        n.target = "iqn.2018-06.de.suse:01"
        n.address = "192.168.122.1"
        n.port = 3260
        n.interface = "default"
      end
    end

    before do
      allow(Yast::IscsiClientLib).to receive(:default_startup_status).and_return("onboot")
      allow(Yast::IscsiClientLib).to receive(:currentRecord=)
      allow(Yast::IscsiClientLib).to receive(:login_into_current).and_return(logged)
      allow(Yast::IscsiClientLib).to receive(:setStartupStatus).and_return(true)
    end

    context "if the login succeeds" do
      let(:logged) { true }

      it "registers the disks of the target as multipath" do
        expect(multipath).to receive(:register_target).with("iqn.2018-06.de.suse:01")

        expect(subject.login(node)).to eq(true)
      end
    end

    context "if the login fails" do
      let(:logged) { false }

      it "does not register any disk" do
        expect(multipath).to_not receive(:register_target)

        expect(subject.login(node)).to eq(false)
      end
    end
  end

  describe "#activate" do
    before do
      allow(Yast::IscsiClientLib).to receive(:getiBFT).and_return({})
      allow(Yast::IscsiClientLib).to receive(:checkInitiatorName).and_return(true)
      allow(Yast::Service).to receive(:restart)
      allow(subject).to receive(:sleep)
      allow(Yast::IscsiClientLib).to receive(:getConfig)
      allow(Yast::IscsiClientLib).to receive(:autoLogOn).and_return(true)
    end

    it "registers the disks of the existing sessions as multipath" do
      expect(multipath).to receive(:register_all)

      expect(subject.activate).to eq(true)
    end
  end
end
