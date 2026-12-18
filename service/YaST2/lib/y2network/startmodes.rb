# frozen_string_literal: true

# Copyright (c) [2019-2026] SUSE LLC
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

require "y2network/startmode"

module Y2Network
  module Startmodes
    class Auto < Startmode
      def initialize(alias_name: nil)
        super("auto", alias_name: alias_name)
      end
    end

    class Hotplug < Startmode
      def initialize
        super("hotplug")
      end
    end

    class Ifplugd < Startmode
      attr_accessor :priority

      def initialize
        @priority = 0
        super("ifplugd")
      end

      def ==(other)
        name == other.name && priority == other.priority
      end
    end

    class Manual < Startmode
      def initialize
        super("manual")
      end
    end

    class Nfsroot < Startmode
      def initialize
        super("nfsroot")
      end
    end

    class Off < Startmode
      def initialize
        super("off")
      end
    end
  end
end
