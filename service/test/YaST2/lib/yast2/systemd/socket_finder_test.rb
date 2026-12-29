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

require_relative "../../../../test_helper"
require_relative "support/stubs"

require "yast2/systemd/socket_finder"

describe Yast2::Systemd::SocketFinder do
  subject(:finder) { described_class.new }

  describe "#for_service" do
    let(:socket) { double("socket") }

    it "returns a socket named after the service" do
      expect(Yast2::Systemd::Socket).to receive(:find).with("cups").and_return(socket)
      expect(finder.for_service("cups")).to eq(socket)
    end

    context "when there is no related socket" do
      before do
        allow(Yast2::Systemd::Socket).to receive(:find).with("httpd").and_return(nil)
      end

      it "returns nil" do
        expect(finder.for_service("httpd")).to be_nil
      end
    end
  end
end
