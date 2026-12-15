# frozen_string_literal: true

require_relative "../../../test_helper"
require_relative "support/shared_setup"

require "bootloader/bootloader_base"

describe Bootloader::BootloaderBase do
  include_context "yast2-bootloader test setup"

  describe "#prepare" do
    let(:new_sysconfig) { double(Bootloader::Sysconfig, write: nil) }

    before do
      allow(Bootloader::Sysconfig).to receive(:new).and_return(new_sysconfig)
      subject.define_singleton_method(:name) { "funny_bootloader" }
    end

    it "writes to sysconfig name of its child" do
      expect(Bootloader::Sysconfig).to receive(:new)
        .with(bootloader: "funny_bootloader")
        .and_return(new_sysconfig)

      subject.prepare
    end

    it "returns true" do
      expect(subject.prepare).to eq(true)
    end
  end

  describe "#read" do
    it "sets read flag" do
      expect(subject.read?).to eq false

      subject.read

      expect(subject.read?).to eq true
    end
  end

  describe "#propose" do
    it "sets proposed flag" do
      expect(subject.proposed?).to eq false

      subject.propose

      expect(subject.proposed?).to eq true
    end
  end

  describe "#summary" do
    it "returns empty string" do
      expect(subject.summary).to eq([])
    end
  end

  describe "#packages" do
    it "returns list containing dracut and kexec-tools packages" do
      expect(subject.packages).to include("dracut", "kexec-tools")
    end
  end

  describe "#merge" do
    it "raises exception if different bootloader type passed" do
      subject.define_singleton_method(:name) { "funny_bootloader" }
      other = described_class.new
      other.define_singleton_method(:name) { "more_funny_bootloader" }

      expect { subject.merge(other) }.to raise_error(RuntimeError)
    end

    it "sets read flag if subject or passed one have it" do
      subject.define_singleton_method(:name) { "funny_bootloader" }
      other = described_class.new
      other.define_singleton_method(:name) { "funny_bootloader" }

      other.read

      subject.merge(other)
      expect(subject.read?).to eq true
    end

    it "sets propose flag if subject or passed one have it" do
      subject.define_singleton_method(:name) { "funny_bootloader" }
      other = described_class.new
      other.define_singleton_method(:name) { "funny_bootloader" }

      other.propose

      subject.merge(other)
      expect(subject.proposed?).to eq true
    end
  end
end
