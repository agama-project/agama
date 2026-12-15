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

Yast.import "String"

describe Yast::String do
  before do
    # ensure proper default locale
    ENV["LC_ALL"] = "C"
  end

  describe ".Quote" do
    it "returns empty string if nil passed" do
      expect(subject.Quote(nil)).to eq ""
    end

    it "returns all single quotes escaped" do
      expect(subject.Quote("")).to eq ""
      expect(subject.Quote("a")).to eq "a"
      expect(subject.Quote("a'b")).to eq "a'\\''b"
      expect(subject.Quote("a'b'c")).to eq "a'\\''b'\\''c"
    end
  end

  describe ".FirstChunk" do
    it "returns first part s splitted by any of separators" do
      expect(subject.FirstChunk("a b", " ")).to eq "a"
      expect(subject.FirstChunk("a b", "\n\t ")).to eq "a"
      expect(subject.FirstChunk("abc def", "\n\t ")).to eq "abc"
    end

    it "returns s string if there is no match of separators" do
      expect(subject.FirstChunk("a b", "\t")).to eq "a b"
    end

    it "returns empty string if s is nil" do
      expect(subject.FirstChunk(nil, "\t")).to eq ""
    end

    it "returns empty string if separators is nil" do
      expect(subject.FirstChunk("a b", nil)).to eq ""
    end
  end

  describe ".Replace" do
    it "returns string with all source substring replaced by target" do
      arg = "abcdabcdab"
      expected_output = "12cd12cd12"

      expect(subject.Replace(arg, "ab", "12")).to eq expected_output
    end

    it "recursive replace parts if replacement create again source matching" do
      arg = "abbaabbaa"
      expected_output = "bbbbaaaaa"

      expect(subject.Replace(arg, "ab", "ba")).to eq expected_output
    end

    it "return nil if text is nil" do
      expect(subject.Replace(nil, "ab", "12")).to eq nil
    end

    it "returns unmodified text if source is nil" do
      expect(subject.Replace("abc", nil, "12")).to eq "abc"
    end

    it "returns unmodified text if target is nil" do
      expect(subject.Replace("abc", "ab", nil)).to eq "abc"
    end

    it "raises exception if target include source" do
      expect { subject.Replace("abc", "ab", "abcde") }.to raise_error(RuntimeError)
      expect { subject.Replace("abc", "ab", "ab") }.to raise_error(RuntimeError)
    end
  end

  describe ".FormatFilename" do
    it "returns truncated middle part of directory to fit len" do
      expect(subject.FormatFilename("/really/long/file/name", 15)).to eq "/.../file/name"
      expect(subject.FormatFilename("/really/long/file/name/", 15)).to eq "/.../file/name/"
      expect(subject.FormatFilename("/really/long/file/name", 10)).to eq "/.../name"
    end

    it "returns whole file_path if it fits len" do
      expect(subject.FormatFilename("/really/long/file/name", 50)).to eq "/really/long/file/name"
    end

    it "never removes the last part of name" do
      expect(subject.FormatFilename("/really/long/file/name", 3)).to eq ".../name"
    end

    it "can remove first part of path" do
      expect(subject.FormatFilename("/really/long/file/name", 5)).to eq ".../name"
    end

    it "returns nil if file_path is nil" do
      expect(subject.FormatFilename(nil, 5)).to eq nil
    end

    it "returns file_len truncated by second path element if len is nil" do
      expect(subject.FormatFilename("/really/long/file/name", nil)).to eq "/really/.../file/name"
    end
  end

end
