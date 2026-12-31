# Copyright (c) [2019] SUSE LLC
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

# Vendored from yast2-network's network/src/lib/y2network/autoinst_profile/route_section.rb.
# This is a permanent fork (see service/YaST2/README.md): the `yast2-network`
# RPM is no longer a runtime dependency of Agama.

require "installation/autoinst_profile/section_with_attributes"

module Y2Network
  module AutoinstProfile
    # This class represents an AutoYaST <route> section under <routing>
    #
    #  <route>
    #    <destination>192.168.1.0</destination>
    #    <device>eth0</device>
    #    <extrapara>foo</extrapara>
    #    <gateway>-</gateway>
    #    <netmask>-</netmask>
    #  </route>
    #
    # @see RoutingSection
    class RouteSection < ::Installation::AutoinstProfile::SectionWithAttributes
      def self.attributes
        [
          { name: :destination },
          { name: :netmask },
          { name: :device },
          { name: :gateway },
          { name: :extrapara }
        ]
      end

      define_attr_accessors

      # @!attribute destination
      #  @return [String] Route destination

      # @!attribute device
      #  @return [String] Interface name

      # @!attribute extrapara
      #  @return [String] Route options

      # @!attribute gateway
      #  @return [String] Route gateway

      # @!attribute netmask
      #  @return [String] Netmask

      # Method used by {.new_from_hashes} to populate the attributes.
      #
      # @param hash [Hash] see {.new_from_hashes}
      # @return [Boolean]
      def init_from_hashes(hash)
        @destination = destination_from_hash(hash)
        @gateway = gateway_from_hash(hash)
        @netmask = netmask_from_hash(hash)
        @device = device_from_hash(hash)
        @extrapara = hash["extrapara"]

        true
      end

      # Returns the collection name
      #
      # @return [String] "routes"
      def collection_name
        "routes"
      end

    private

      def destination_from_hash(hash)
        (hash["destination"] == "default") ? :default : hash["destination"]
      end

      def gateway_from_hash(hash)
        hash["gateway"] if hash["gateway"] != "-"
      end

      def netmask_from_hash(hash)
        hash["netmask"] if hash["netmask"] != "-"
      end

      def device_from_hash(hash)
        hash["device"] if hash["device"] != "-"
      end
    end
  end
end
