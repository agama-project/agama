# frozen_string_literal: true

# Copyright (c) [2022] SUSE LLC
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
require "agama/config"
require "agama/dbus/bus"
require "agama/dbus/service_runner"
require "agama/dbus/storage_service"
require "agama/storage/manager"

describe Agama::DBus::ServiceRunner do
  subject(:runner) { Agama::DBus::ServiceRunner.new(:storage) }

  let(:storage) { instance_double(Agama::Storage::Manager) }
  let(:bus) { instance_double(Agama::DBus::Bus) }
  let(:service) do
    instance_double(Agama::DBus::StorageService, start: nil, bus: bus, tear_down: nil)
  end
  let(:main_loop) { instance_double(::DBus::Main, run: nil, quit: nil) }

  before do
    allow(Agama::Storage::Manager).to receive(:new).and_return(storage)
    allow(Agama::DBus::StorageService).to receive(:new).and_return(service)
    allow(::DBus::Main).to receive(:new).and_return(main_loop)
    allow(main_loop).to receive(:<<).with(bus)
  end

  describe "#run" do
    it "starts the service and enters the D-Bus main loop" do
      expect(service).to receive(:start)
      expect(main_loop).to receive(:<<).with(bus)
      expect(main_loop).to receive(:run)
      runner.run
    end
  end

  describe "#stop" do
    it "tears down the service, quits the main loop, and exits" do
      runner.run
      expect(service).to receive(:tear_down)
      expect(main_loop).to receive(:quit)
      expect { runner.send(:stop) }.to raise_error(SystemExit)
    end
  end
end
