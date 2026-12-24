# frozen_string_literal: true

# Copyright (c) [2018] SUSE LLC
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

module Yast2
  module Systemd
    # This class is responsible for finding out which sockets trigger a given service.
    #
    # During installation, where systemd is not fully operational, this class just
    # tries to find a socket named after the service.
    #
    # @example Finding a socket
    #   finder = Yast2::SystemdSocketFinder.new
    #   finder.for_service("cups").class # => Yast2::Systemd::Socket
    class SocketFinder
      # Returns the socket for a given service
      #
      # @param service_name [String] Service name (without the `.service` extension)
      # @return [Yast2::Systemd::Socket, nil]
      def for_service(service_name)
        Yast2::Systemd::Socket.find(service_name)
      end
    end
  end
end
