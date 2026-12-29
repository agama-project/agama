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
#
# Ported from yast2's library/systemd/test/test_helper.rb: shared stubs used by the ported
# Yast::Service / Yast2::Systemd::{Service,Socket,Target,Unit} specs. Opt-in support module
# (included only by the specs that need it), not a global RSpec.configure hook.

require "ostruct"
require "yast2/systemd/unit"
require "yast2/systemd/unit_properties"
require "yast2/systemd/service"
require "yast2/systemd/socket"
require "yast2/systemd/socket_finder"

SYSTEMD_DATA_PATH = File.join(FIXTURES_PATH, "yast2", "systemd")

module SystemctlStubs
  def stub_systemctl(unit)
    case unit
    when :socket
      stub_socket_unit_files
      stub_socket_units
    when :service
      stub_service_unit_files
      stub_service_units
    end
    stub_execute
  end

  def stub_execute(success: true)
    allow(Yast2::Systemctl).to receive(:execute).and_return(
      OpenStruct.new(
        stdout: "success",
        stderr: (success ? +"" : +"failure"),
        exit:   (success ? 0 : 1)
      )
    )
  end

  def stub_socket_unit_files
    allow(Yast2::Systemctl).to receive(:list_unit_files).and_return(<<~LIST
      iscsid.socket                disabled
      avahi-daemon.socket          enabled
      cups.socket                  enabled
      dbus.socket                  static
      dm-event.socket              disabled
    LIST
                                                                   )
  end

  def stub_service_unit_files
    allow(Yast2::Systemctl).to receive(:list_unit_files).and_return(<<~LIST
      single.service                             masked
      smartd.service                             disabled
      smb.service                                disabled
      sshd.service                               enabled
      sssd.service                               enabled
      startpreload.service                       masked
    LIST
                                                                   )
  end

  def stub_service_units
    allow(Yast2::Systemctl).to receive(:list_units).and_return(<<~LIST
      rsyslog.service                       loaded active   running System Logging Service
      scsidev.service                       not-found inactive dead    scsidev.service
      sendmail.service                      not-found inactive dead    sendmail.service
      sshd.service                          loaded active   running OpenSSH Daemon
      sssd.service                          loaded active   running System Security Services Daemon
      SuSEfirewall2.service                 loaded inactive dead    SuSEfirewall2 phase 2
    LIST
                                                              )
  end

  def stub_socket_units
    allow(Yast2::Systemctl).to receive(:list_units).and_return(<<~LIST
      iscsid.socket                loaded active   listening Open-iSCSI iscsid Socket
      avahi-daemon.socket          loaded active   running   Avahi mDNS/DNS-SD Stack Activation Socket
      cups.socket                  loaded inactive dead      CUPS Printing Service Sockets
      dbus.socket                  loaded active   running   D-Bus System Message Bus Socket
      dm-event.socket              loaded inactive dead      Device-mapper event daemon FIFOs
      lvm2-lvmetad.socket          loaded inactive dead      LVM2 metadata daemon socket
      pcscd.socket                 loaded active   listening PC/SC Smart Card Daemon Activation Socket
    LIST
                                                              )
  end
end

module SystemdUnitStubs
  def stub_unit_command(success: true)
    allow_any_instance_of(Yast2::Systemd::Unit)
      .to receive(:command)
      .and_return(
        OpenStruct.new(
          stdout: +"",
          stderr: (success ? +"" : +"failure"),
          exit:   (success ? 0 : 1)
        )
      )
  end
end

module SystemdSocketStubs
  include SystemctlStubs
  include SystemdUnitStubs

  def load_socket_properties(socket_name)
    OpenStruct.new(
      stdout: File.read(File.join(SYSTEMD_DATA_PATH, "#{socket_name}_socket_properties")),
      stderr: +"",
      exit:   0
    )
  end

  def stub_sockets(socket: "iscsid")
    stub_unit_command
    stub_systemctl(:socket)
    properties = load_socket_properties(socket)
    allow_any_instance_of(Yast2::Systemd::UnitProperties)
      .to receive(:load_systemd_properties)
      .and_return(properties)
  end
end

module SystemdServiceStubs
  include SystemctlStubs
  include SystemdUnitStubs

  def stub_services(service: "sshd")
    stub_unit_command
    stub_systemctl(:service)
    properties = load_service_properties(service)
    allow_any_instance_of(Yast2::Systemd::UnitProperties)
      .to receive(:load_systemd_properties)
      .and_return(properties)
  end

  def load_service_properties(service_name)
    OpenStruct.new(
      stdout: File.read(File.join(SYSTEMD_DATA_PATH, "#{service_name}_service_properties")),
      stderr: +"",
      exit:   0
    )
  end
end
