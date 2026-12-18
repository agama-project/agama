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

require "agama/issue"
require "agama/storage/actions_generator"
require "agama/storage/proposal_strategies"
require "agama/storage/issue_classes"
require "agama/storage/system"
require "json"
require "yast"
require "y2storage"

module Agama
  module Storage
    # Class used for calculating a storage proposal.
    class Proposal
      include Yast::I18n

      # @param storage_system [Storage::System]
      # @param logger [Logger]
      def initialize(storage_system, logger: nil)
        textdomain "agama"

        @storage_system = storage_system
        @logger = logger || Logger.new($stdout)
      end

      # Whether the proposal was already calculated.
      #
      # @return [Boolean]
      def calculated?
        !proposal.nil?
      end

      # Whether the proposal was successfully calculated.
      #
      # @return [Boolean]
      def success?
        calculated? && !proposal.failed? && issues.none?
      end

      # Calculates a new proposal using the agama strategy.
      #
      # @param product_config [Agama::Config]
      # @param config [Agama::Storage::Config] Config to solve and use. It is modified.
      #
      # @todo The config should be already solved (a solved config references system devices, so it
      #   cannot be copied or solved again), see Y2Storage::AgamaProposal#calculate_proposal.
      # @param bootloader_config [Agama::Storage::BootloaderConfig] Solved bootloader config.
      # @return [Boolean] Whether the proposal successes.
      def calculate_agama(product_config, config, bootloader_config)
        logger.info("Calculating proposal with agama strategy: #{config.inspect}")
        clear
        @strategy = ProposalStrategies::Agama.new(
          product_config, storage_system, config, bootloader_config.copy, logger
        )
        calculate
      end

      # Calculates a new proposal using the autoyast strategy.
      #
      # @param product_config [Agama::Config]
      # @param partitioning [Array<Hash>] Hash-based representation of the <partitioning> section
      #   of the AutoYaST profile.
      # @param bootloader_config [Agama::Storage::BootloaderConfig] Solved bootloader config.
      # @return [Boolean] Whether the proposal successes.
      def calculate_autoyast(product_config, partitioning, bootloader_config)
        logger.info("Calculating proposal with autoyast strategy: #{partitioning}")
        clear
        # Ensures keys are strings.
        partitioning = JSON.parse(partitioning.to_json)
        @strategy = ProposalStrategies::Autoyast
          .new(product_config, storage_system, partitioning, bootloader_config.copy, logger)
        calculate
      end

      # Storage actions.
      #
      # @return [Array<Action>]
      def actions
        return [] unless proposal&.devices

        probed = storage_manager.probed
        target = proposal.devices

        ActionsGenerator.new(probed, target).generate
      end

      # List of issues.
      #
      # @return [Array<Issue>]
      def issues
        items = []

        case @calculate_error
        when Y2Storage::NoDiskSpaceError
          items << failed_issue
        when Y2Storage::Error
          items << exception_issue(@calculate_error)
        else
          items << failed_issue if proposal&.failed?
        end

        items.concat(strategy.issues) if strategy
        items
      end

      # Whether the guided strategy was used for calculating the current proposal.
      #
      # @return [Boolean] Always false because the guided strategy does not longer exists
      def guided?
        false
      end

      # Forgets the calculated proposal, restoring the staging devicegraph to the probed one.
      #
      # Used when there is a reason for not calculating a new proposal (e.g., issues in the config),
      # so the previous result is not kept as the current one.
      def reset
        clear
        storage_manager.staging = storage_manager.probed if storage_manager.probed?
      end

    private

      # @return [Storage::System]
      attr_reader :storage_system

      # @return [Logger]
      attr_reader :logger

      # @return [ProposalStrategies::Base]
      attr_reader :strategy

      # Forgets the strategy and the error of the previous calculation.
      def clear
        @strategy = nil
        @calculate_error = nil
      end

      # Calculates a new proposal with the assigned strategy.
      #
      # @return [Boolean] Whether the proposal successes.
      def calculate
        return false unless storage_manager.probed?

        @calculate_error = nil
        begin
          strategy.calculate
        rescue Y2Storage::Error => e
          @calculate_error = e
        rescue StandardError => e
          raise e
        end

        success?
      end

      # @return [Y2Storage::Proposal::Base, nil]
      def proposal
        return unless strategy

        storage_manager.proposal
      end

      # @return [Y2Storage::StorageManager]
      def storage_manager
        Y2Storage::StorageManager.instance
      end

      # Issue representing the proposal is not valid.
      #
      # @return [Issue]
      def failed_issue
        Issue.new(
          _("Cannot calculate a valid storage setup with the current configuration"),
          kind: IssueClasses::PROPOSAL
        )
      end

      # Issue to communicate a generic Y2Storage error.
      #
      # @return [Issue]
      def exception_issue(error)
        Issue.new(
          _("A problem occurred while calculating the storage setup"),
          kind:    IssueClasses::PROPOSAL,
          details: error.message
        )
      end
    end
  end
end
