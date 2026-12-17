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
require "agama/storage/iscsi/multipath"
require "tmpdir"
require "fileutils"

describe Agama::Storage::ISCSI::Multipath do
  subject { described_class.new(logger: logger, sessions_dir: sessions_dir) }

  let(:logger) { Logger.new($stdout, level: :warn) }
  let(:sessions_dir) { Dir.mktmpdir }

  after { FileUtils.remove_entry(sessions_dir) }

  # Creates a fake iSCSI session in sysfs with the given disks.
  def add_session(number, target, disks)
    session = File.join(sessions_dir, "session#{number}")
    FileUtils.mkdir_p(session)
    File.write(File.join(session, "targetname"), "#{target}\n")
    disks.each_with_index do |disk, index|
      host = "#{number}:0:0:#{index}"
      path = File.join(session, "device", "target#{number}:0:0", host, "block", disk)
      FileUtils.mkdir_p(path)
    end
  end

  let(:target) { "iqn.2018-06.de.suse:01" }

  describe "#sessions?" do
    context "without sessions" do
      it "returns false" do
        expect(subject.sessions?).to eq(false)
      end
    end

    context "with sessions" do
      before { add_session(1, target, []) }

      it "returns true" do
        expect(subject.sessions?).to eq(true)
      end
    end
  end

  describe "#disks" do
    before do
      add_session(1, target, ["sda", "sdb"])
      add_session(2, target, ["sdc", "sdd"])
      add_session(3, "iqn.other", ["sde"])
    end

    it "returns the disks of all the sessions of the target" do
      expect(subject.disks(target)).to eq(["sda", "sdb", "sdc", "sdd"])
    end

    it "returns an empty list for an unknown target" do
      expect(subject.disks("iqn.unknown")).to eq([])
    end

    context "if a session has no target name (e.g., it is being removed)" do
      before { FileUtils.rm(File.join(sessions_dir, "session3", "targetname")) }

      it "ignores the session" do
        expect(subject.disks(target)).to eq(["sda", "sdb", "sdc", "sdd"])
      end
    end
  end

  describe "#register_target" do
    before do
      add_session(1, target, ["sda", "sdb"])
      allow(Yast::Execute).to receive(:locally)
      allow(Yast::Execute).to receive(:locally!)
    end

    it "registers every disk of the target with multipath" do
      expect(Yast::Execute).to receive(:locally!).with("multipath", "-a", "/dev/sda")
      expect(Yast::Execute).to receive(:locally!).with("multipath", "-a", "/dev/sdb")

      expect(subject.register_target(target)).to eq(true)
    end

    context "if multipath refuses a disk" do
      before do
        allow(Yast::Execute).to receive(:locally!).with("multipath", "-a", "/dev/sda")
          .and_raise(Cheetah::ExecutionFailed.new(["multipath"], nil, nil, nil))
      end

      it "registers the rest of disks" do
        expect(Yast::Execute).to receive(:locally!).with("multipath", "-a", "/dev/sdb")

        expect(subject.register_target(target)).to eq(true)
      end
    end

    context "if registering fails for any other reason (e.g., multipath is missing)" do
      before do
        allow(Yast::Execute).to receive(:locally!).with("multipath", "-a", "/dev/sda")
          .and_raise(Errno::ENOENT)
      end

      it "does not raise and registers the rest of disks" do
        expect(Yast::Execute).to receive(:locally!).with("multipath", "-a", "/dev/sdb")

        expect(subject.register_target(target)).to eq(true)
      end
    end

    context "if the target has no disks" do
      before do
        stub_const("Agama::Storage::ISCSI::Multipath::DISKS_TIMEOUT", 0)
      end

      it "returns false" do
        expect(subject.register_target("iqn.unknown")).to eq(false)
      end
    end
  end

  describe "#unregister_target" do
    before do
      add_session(1, target, ["sda", "sdb"])
      allow(Yast::Execute).to receive(:locally!)
    end

    it "removes the WWID of every disk of the target" do
      expect(Yast::Execute).to receive(:locally!).with("multipath", "-w", "/dev/sda")
      expect(Yast::Execute).to receive(:locally!).with("multipath", "-w", "/dev/sdb")

      expect(subject.unregister_target(target)).to eq(true)
    end

    context "if the target has other sessions" do
      before { add_session(2, target, ["sdc", "sdd"]) }

      it "does not remove any WWID" do
        expect(Yast::Execute).to_not receive(:locally!)

        expect(subject.unregister_target(target)).to eq(false)
      end
    end

    context "if multipath fails" do
      before { allow(Yast::Execute).to receive(:locally!).and_raise(Errno::ENOENT) }

      it "does not raise" do
        expect(subject.unregister_target(target)).to eq(false)
      end
    end
  end

  describe "#register_all" do
    before do
      add_session(1, target, ["sda"])
      add_session(2, target, ["sdb"])
      add_session(3, "iqn.other", ["sdc"])
      allow(Yast::Execute).to receive(:locally)
      allow(Yast::Execute).to receive(:locally!)
    end

    it "registers the disks of every target once" do
      expect(Yast::Execute).to receive(:locally!).with("multipath", "-a", "/dev/sda")
      expect(Yast::Execute).to receive(:locally!).with("multipath", "-a", "/dev/sdb")
      expect(Yast::Execute).to receive(:locally!).with("multipath", "-a", "/dev/sdc")

      expect(subject.register_all).to eq(true)
    end

    context "without sessions" do
      before { FileUtils.rm_rf(Dir.glob(File.join(sessions_dir, "*"))) }

      it "returns false" do
        expect(Yast::Execute).to_not receive(:locally!)

        expect(subject.register_all).to eq(false)
      end
    end
  end
end
