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
require "y2iscsi_client/timeout_process"

describe Y2IscsiClient::TimeoutProcess do
  describe ".run" do
    context "when command succeed" do
      it "returns true and its stdout" do
        expect(described_class.run(["echo", "15\n50"])).to eq([true, ["15", "50"]])
      end
    end

    context "when command failed" do
      # a command that produces stdout AND stderr AND fails
      let(:command) { ["sh", "-c", "echo Copying data; echo >&2 Giving up; false"] }

      it "logs error with its stderr" do
        expect(described_class.log).to receive(:error).with("Giving up\n")

        described_class.run(command)
      end

      it "does not log any error if silent mode was requested" do
        expect(described_class.log).to_not receive(:error)

        described_class.run(command, silent: true)
      end

      it "returns false and its stdout" do
        expect(described_class.run(command)).to eq([false, ["Copying data"]])
      end
    end

    context "when command runs after timeout" do
      # a command that produces stdout AND stderr AND takes a long time
      let(:command) { ["sh", "-c", "echo Copying data; echo >&2 Mars is too far; sleep 999"] }

      it "logs generic error if silent mode was not requested" do
        expect(described_class.log).to receive(:error).with("Command timed out")

        described_class.run(command, seconds: 1)
      end

      it "does not log any error if silent mode was requested" do
        expect(described_class.log).to_not receive(:error)

        described_class.run(command, seconds: 1, silent: true)
      end

      it "returns false and its stdout" do
        expect(described_class.run(command, seconds: 1)).to eq([false, ["Copying data"]])
      end
    end
  end
end
