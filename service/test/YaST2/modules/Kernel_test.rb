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

Yast.import "Kernel"

describe Yast::Kernel do
  before do
    Yast.y2milestone "--- test ---"
    # reset variables
    subject.main
  end

  describe ".ParseInstallationKernelCmdline" do
    before do
      allow(Yast::SCR).to receive(:Dir).with(path(".etc.install_inf")).and_return(["CmdLine"])
      allow(Yast::SCR).to receive(:Read).with(path(".etc.install_inf.Cmdline")).and_return(cmdline)
      allow(::File).to receive(:exist?).and_return(false)
      allow(Yast::Stage).to receive(:initial).and_return(true)
      allow(Yast::Arch).to receive(:architecture).and_return("x86_64")
    end

    context "for common options" do
      let(:cmdline) { "splash=verbose silent" }

      it "adds options to CmdLine" do
        subject.ParseInstallationKernelCmdline
        expect(subject.GetCmdLine).to eq " splash=verbose silent"
      end
    end

    context "when command line contain newline" do
      let(:cmdline) { "splash=verbose silent\n" }

      it "deletes this newline from CmdLine" do
        subject.ParseInstallationKernelCmdline
        expect(subject.GetCmdLine).to eq " splash=verbose silent"
      end
    end

    context "when command line contain vga= key" do
      let(:cmdline) { "vga=ask splash=verbose silent\n" }

      it "deletes vga parameter from CmdLine" do
        subject.ParseInstallationKernelCmdline
        expect(subject.GetCmdLine).to eq " splash=verbose silent"
      end

      it "sets vgaType" do
        subject.ParseInstallationKernelCmdline
        expect(subject.GetVgaType).to eq "ask"
      end
    end

    context "when command line value including quotes" do
      let(:cmdline) { " splash=\"verbose, silent\" text=abc\n" }

      it "it adds it to CmdLine correctly" do
        subject.ParseInstallationKernelCmdline
        expect(subject.GetCmdLine).to eq " splash=\"verbose, silent\" text=abc"
      end
    end

    # FIXME: we do backslash escapes but in fact
    # the kernel does not care about any backslashes, only about double quotes
    context "when command line value including escaped quotes" do
      let(:cmdline) { " splash=\"verbose\\\", silent\" text=\\\"abc\n" }

      it "it adds it to CmdLine correctly" do
        subject.ParseInstallationKernelCmdline
        expect(subject.GetCmdLine).to eq " splash=\"verbose\\\", silent\" text=\\\"abc"
      end
    end

    context "when value of parameter contain '='" do
      let(:cmdline) { " splash=verbose silent pci=hpiosize=0,hpmemsize=0,nobar\n" }

      it "it adds it to CmdLine correctly" do
        subject.ParseInstallationKernelCmdline
        expect(subject.GetCmdLine).to eq " splash=verbose silent pci=hpiosize=0,hpmemsize=0,nobar"
      end
    end

    context "when there is special characters for filter on s390" do
      let(:cmdline) { " splash=verbose silent User=root init=5 ramdisk_size=5G\n" }

      before do
        allow(Yast::Arch).to receive(:architecture).and_return("s390_64")
      end

      it "it filters it out of CmdLine" do
        subject.ParseInstallationKernelCmdline
        expect(subject.GetCmdLine).to eq " splash=verbose silent"
      end
    end
  end

  describe ".propose_hibernation?" do
    context "on non-intel architectures" do
      before do
        allow(Yast::Arch).to receive(:architecture).and_return("s390_64")
      end

      it "returns false" do
        expect(subject.propose_hibernation?).to eq false
      end
    end

    context "on intel architecture" do
      before do
        allow(Yast::Arch).to receive(:architecture).and_return("x86_64")
      end

      it "returns true" do
        expect(subject.propose_hibernation?).to eq true
      end
    end
  end
end
