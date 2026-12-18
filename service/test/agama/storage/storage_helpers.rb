# frozen_string_literal: true

# Copyright (c) [2022-2026] SUSE LLC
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
require "rspec"
require "agama/config"
require "agama/storage/bootloader_config_solver"
require "agama/storage/config_solver"
require "y2storage"

module Agama
  module RSpec
    # RSpec extension to add Y2Storage specific helpers
    module StorageHelpers
      # See {#mock_storage_probing} and {#mock_hwinfo}
      # Solves the configs as the storage manager does before calculating a proposal.
      #
      # @note The configs are modified.
      #
      # @param config [Agama::Storage::Config]
      # @param bootloader_config [Agama::Storage::BootloaderConfig]
      # @param storage_system [Agama::Storage::System]
      # @param product_config [Agama::Config, nil]
      def solve_configs(config, bootloader_config, storage_system, product_config = nil)
        product_config ||= Agama::Config.new
        Agama::Storage::BootloaderConfigSolver.new(product_config).solve(bootloader_config)
        Agama::Storage::ConfigSolver
          .new(product_config, bootloader_config, storage_system)
          .solve(config)
      end

      def mock_storage(devicegraph: "empty-hd-50GiB.yaml", hwinfo: Y2Storage::HWInfoDisk.new)
        mock_hwinfo(hwinfo)
        mock_storage_probing(devicegraph)
      end

      # Mocks the Y2Storage probing process using the devicegraph described by the
      # provided fixture file
      #
      # @param devicegraph_file [String] name of the XML or Yaml file in the fixtures directory
      def mock_storage_probing(devicegraph_file)
        manager = Y2Storage::StorageManager.create_test_instance

        path = File.join(FIXTURES_PATH, devicegraph_file)
        if path.end_with?(".xml")
          manager.probe_from_xml(path)
        else
          manager.probe_from_yaml(path)
        end
      end

      # Mocks all Y2Storage calls to HWInfo with the information provided by the given struct
      #
      # @param hwinfo [Y2Storage::HWInfoDisk] disk information used for all the calls
      def mock_hwinfo(hwinfo)
        allow_any_instance_of(Y2Storage::HWInfoReader).to receive(:for_device).and_return(hwinfo)
      end
    end
  end
end
