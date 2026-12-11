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
require "agama/http/clients/questions"
require "agama/question"
require "agama/answer"
require "stringio"

describe Agama::HTTP::Clients::Questions do
  subject { described_class.new(logger) }

  let(:log_output) { StringIO.new }
  let(:logger) { Logger.new(log_output) }

  let(:question) do
    Agama::Question.from_api(
      "id"            => 1,
      "class"         => "storage.luks",
      "text"          => "Enter LUKS passphrase",
      "actions"       => [{ "id" => "decrypt" }, { "id" => "skip" }],
      "defaultAction" => "skip"
    )
  end

  let(:answer) { Agama::Answer.new(:decrypt, "super_secret_luks_password") }

  describe "#ask" do
    before do
      allow(subject).to receive(:add).with(question).and_return(question)
      allow(subject).to receive(:wait_answer).with(1).and_return(answer)
      allow(subject).to receive(:delete).with(1)
    end

    it "logs the question text and only the answer action, withholding secret values" do
      result = subject.ask(question)
      expect(result).to eq(answer)

      log_content = log_output.string
      expect(log_content).to include("Enter LUKS passphrase decrypt")
      expect(log_content).not_to include("super_secret_luks_password")
    end
  end
end
