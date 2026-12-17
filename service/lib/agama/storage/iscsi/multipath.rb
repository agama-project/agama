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

        # Registers the WWIDs of the disks of all the sessions.
        #
        # Useful for the sessions that were not created by Agama (e.g., iBFT or automatic login).
        #
        # @return [Boolean] Whether any disk was registered.
        def register_all
          targets.map { |t| register_target(t) }.any?
        end

        # Removes the WWIDs of the disks of the target from the multipath WWIDs file.
        #
        # Nothing is done if the target has more than one session, because the remaining sessions
        # still need the WWIDs. Call it before closing the session, the disks must still exist.
        #
        # @param target [String] Name of the iSCSI target.
        # @return [Boolean] Whether any disk was unregistered.
        def unregister_target(target)
          return false if target_sessions(target).size > 1

          devices = disks(target)
          logger.info("Unregistering iSCSI disks of #{target} from multipath: #{devices.inspect}")
          devices.map { |d| unregister_disk(d) }.any?
        end

        # Names of the disks (e.g., "sda") of the sessions of the given target.
        #
        # @param target [String] Name of the iSCSI target.
        # @return [Array<String>]
        def disks(target)
          target_sessions(target)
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

        # Paths of the sessions of the given target.
        #
        # @param target [String]
        # @return [Array<String>]
        def target_sessions(target)
          session_paths.select { |s| target_name(s) == target }
        end

        # Names of the targets of the current sessions.
        #
        # @return [Array<String>]
        def targets
          session_paths.map { |s| target_name(s) }.compact.uniq
        end

        # Name of the target of the given session.
        #
        # @param session [String] Path of the session in sysfs.
        # @return [String, nil] nil if the session is gone.
        def target_name(session)
          File.read(File.join(session, "targetname")).strip
        rescue SystemCallError
          # The session may disappear at any time, e.g., during a logout.
          nil
        end

        # Waits until the disks of the target are available.
        #
        # Disks are scanned asynchronously after the login. Note that the wait finishes as soon as
        # the target has any disk. That is enough because the WWIDs of the disks of a target are
        # the same for all its sessions (portals), so a disk of a new session that is not there
        # yet is already registered through the disk of a previous session.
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

        # Waits until udev processes the pending events.
        def settle
          Yast::Execute.locally("udevadm", "settle", "--timeout=20")
        rescue StandardError => e
          logger.warn("Could not wait for udev: #{e.message}")
        end

        # Removes the WWID of the disk.
        #
        # @param name [String] Disk name (e.g., "sda").
        # @return [Boolean] Whether the WWID was removed.
        def unregister_disk(name)
          Yast::Execute.locally!("multipath", "-w", "/dev/#{name}")
          true
        rescue StandardError => e
          logger.warn("Could not unregister /dev/#{name} from multipath: #{e.message}")
          false
        end

        # Registers the WWID of the disk.
        #
        # @param name [String] Disk name (e.g., "sda").
        # @return [Boolean] Whether the WWID was registered.
        def register_disk(name)
          # Note that "multipath -a" fails for blacklisted devices, which is fine.
          Yast::Execute.locally!("multipath", "-a", "/dev/#{name}")
          true
        rescue StandardError => e
          # Registering is best effort, it must not break the iSCSI login (e.g., multipath missing).
          logger.warn("Could not register /dev/#{name} as multipath: #{e.message}")
          false
        end
      end
    end
  end
end
