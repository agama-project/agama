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

require "yast"
require "yast2/execute"

module Agama
  module Storage
    module ISCSI
      # Helpers to treat the disks of iSCSI sessions as multipath devices from the very first path.
      #
      # Multipath is assumed for networked storage. The WWIDs of the disks of an iSCSI session are
      # registered in the multipath WWIDs file as soon as the session is created, so multipath
      # considers them multipath devices even if only one path is available yet. Otherwise, the
      # stack (e.g., LVM) could be activated on top of a single raw path, which would prevent
      # multipath from using that path later, when the rest of the paths are connected.
      #
      # See https://github.com/agama-project/agama/issues/4251.
      class Multipath
        SESSIONS_DIR = "/sys/class/iscsi_session"
        private_constant :SESSIONS_DIR

        # Seconds to wait for the disks of a new session to show up.
        DISKS_TIMEOUT = 10
        private_constant :DISKS_TIMEOUT

        # @param logger [Logger, nil]
        # @param sessions_dir [String] Directory with the iSCSI sessions (see sysfs).
        def initialize(logger: nil, sessions_dir: SESSIONS_DIR)
          @logger = logger || ::Logger.new($stdout)
          @sessions_dir = sessions_dir
        end

        # Whether there is any iSCSI session.
        #
        # @return [Boolean]
        def sessions?
          !session_paths.empty?
        end

        # Registers the WWIDs of the disks of the sessions of the given target.
        #
        # @param target [String] Name of the iSCSI target.
        # @return [Boolean] Whether any disk was registered.
        def register_target(target)
          wait_for_disks(target)
          devices = disks(target)
          logger.info("Registering iSCSI disks of #{target} as multipath: #{devices.inspect}")

          devices.map { |d| register_disk(d) }.any?
        end

        # Names of the disks (e.g., "sda") of the sessions of the given target.
        #
        # @param target [String] Name of the iSCSI target.
        # @return [Array<String>]
        def disks(target)
          session_paths
            .select { |s| File.read(File.join(s, "targetname")).strip == target }
            .flat_map { |s| Dir.glob(File.join(s, "device", "target*", "*:*:*:*", "block", "*")) }
            .map { |p| File.basename(p) }
            .uniq
            .sort
        end

      private

        # @return [Logger]
        attr_reader :logger

        # @return [String]
        attr_reader :sessions_dir

        # @return [Array<String>]
        def session_paths
          Dir.glob(File.join(sessions_dir, "session*"))
        end

        # Waits until the disks of the target are available.
        #
        # Disks are scanned asynchronously after the login.
        #
        # @param target [String]
        def wait_for_disks(target)
          deadline = Time.now + DISKS_TIMEOUT
          loop do
            settle
            break unless disks(target).empty?
            break if Time.now >= deadline

            sleep(0.5)
          end
        end

        def settle
          Yast::Execute.locally("udevadm", "settle", "--timeout=20")
        end

        # Registers the WWID of the disk.
        #
        # @param name [String] Disk name (e.g., "sda").
        # @return [Boolean] Whether the WWID was registered.
        def register_disk(name)
          # Note that "multipath -a" fails for blacklisted devices, which is fine.
          Yast::Execute.locally!("multipath", "-a", "/dev/#{name}")
          true
        rescue Cheetah::ExecutionFailed => e
          logger.warn("Could not register /dev/#{name} as multipath: #{e.message}")
          false
        end
      end
    end
  end
end
