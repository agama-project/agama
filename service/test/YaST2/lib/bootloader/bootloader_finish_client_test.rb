# frozen_string_literal: true

require_relative "../../../test_helper"
require_relative "support/shared_setup"

require "bootloader/finish_client"
require "bootloader/bootloader_factory"
require "yast2/execute"

describe Bootloader::FinishClient do
  include_context "yast2-bootloader test setup"

  describe "#write" do
    before do
      Yast.import "Arch"

      allow(Yast::Arch).to receive(:architecture).and_return("x86_64")

      Bootloader::BootloaderFactory.current_name = "grub2"
      @current_bl = Bootloader::BootloaderFactory.current
      allow(@current_bl).to receive(:read?).and_return(true)

      @system_bl = Bootloader::Grub2.new
      allow(Bootloader::BootloaderFactory).to receive(:system).and_return(@system_bl)
      allow(@system_bl).to receive(:merge)
      allow(@system_bl).to receive(:read)
      allow(@system_bl).to receive(:write)

      allow(Yast::Execute).to receive(:on_target)
      allow(Yast::Execute).to receive(:on_target!)
    end

    it "calls chreipl on s390 systems" do
      allow(Yast::Arch).to receive(:architecture).and_return("s390_64")

      expect(Yast::Execute).to receive(:on_target!).with("chreipl", "node", "/boot/zipl")

      subject.write
    end

    it "does not call chreipl on non-s390 systems" do
      expect(Yast::Execute).to_not receive(:on_target!).with("chreipl", anything, anything)

      subject.write
    end

    it "runs dracut" do
      expect(Yast::Execute).to receive(:on_target!).with("/usr/bin/dracut", "--force",
        "--regenerate-all")

      subject.write
    end

    it "raises an error if dracut fails" do
      allow(Yast::Execute).to receive(:on_target!).with("/usr/bin/dracut", any_args)
        .and_raise(Cheetah::ExecutionFailed.new([], nil, nil, "dracut error"))

      expect do
        subject.write
      end.to raise_error(RuntimeError, /Regenerating initrd with dracut failed/)
    end

    it "merges system configuration with selected one in installation and set it as current" do
      expect(@system_bl).to receive(:merge).with(@current_bl)
      expect(::Bootloader::BootloaderFactory).to receive(:current=).with(@system_bl)

      subject.write
    end

    it "writes system configuration" do
      expect(@system_bl).to receive(:write)

      subject.write
    end

    it "returns true if everything goes as expect" do
      expect(subject.write).to eq true
    end

    context "when merging the configuration fails with an exception" do
      before do
        allow(@system_bl).to receive(:merge)
          .and_raise(Bootloader::BrokenConfiguration, "Broken message")
      end

      it "raises the exception" do
        expect { subject.write }.to raise_error(Bootloader::BrokenConfiguration, /Broken message/)
      end
    end
  end
end
