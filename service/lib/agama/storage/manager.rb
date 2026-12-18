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

require "agama/config"
require "agama/http/clients/questions"
require "agama/issue"
require "agama/storage/actions_generator"
require "agama/storage/bootloader_manager"
require "agama/storage/callbacks"
require "agama/storage/config_checker"
require "agama/storage/config_conversions"
require "agama/storage/config_solver"
require "agama/storage/model_support_checker"
require "agama/storage/config_json_generator"
require "agama/storage/finisher"
require "agama/storage/umounter"
require "agama/storage/iscsi/manager"
require "agama/storage/proposal"
require "agama/storage/system"
require "agama/with_locale"
require "yast/i18n"
require "y2storage/bootloader_type"
require "y2storage/clients/inst_prepdisk"
require "y2storage/feature"
require "y2storage/luks"
require "y2storage/storage_manager"

module Agama
  module Storage
    # Manager to handle storage configuration
    class Manager
      include Yast::I18n
      include WithLocale

      # @return [Agama::Config]
      attr_reader :product_config

      # Storage config as given to {#configure}.
      #
      # @return [Hash, nil] nil if no config was given (the default configs were used).
      attr_reader :source_config_json

      # Storage config used for calculating the proposal. It is the given config or, if none was
      # given, the generated one. It is set even if the proposal failed.
      #
      # @return [Hash, nil] nil if storage was not configured yet.
      attr_reader :config_json

      # @return [BootloaderManager]
      attr_reader :bootloader

      # Solved storage config.
      #
      # @return [Storage::Config, nil] nil if the storage was not configured yet or if the config
      #   is not an Agama config (e.g., AutoYaST).
      attr_reader :solved_config

      # Storage system (probed devices).
      #
      # @return [Storage::System]
      attr_reader :storage_system

      # @return [Array<Issue>]
      attr_reader :issues

      # @param logger [Logger, nil]
      def initialize(logger: nil)
        @logger = logger || Logger.new($stdout)
        @bootloader = BootloaderManager.new(logger)
        @issues = []
        @config_issues = []
        @storage_system = Storage::System.new
        update_product_config(Agama::Config.new)
      end

      # Assigns a new product config.
      #
      # @param product_config [Agama::Config]
      def update_product_config(product_config)
        # The solved bootloader config depends on the product.
        bootloader.discard_solved if @product_config != product_config
        @product_config = product_config
      end

      def activated?
        !!@activated
      end

      # Resets any information regarding activation of devices that may be cached by Y2Storage.
      #
      # Note this does NOT deactivate any device. There is not way to revert a previous activation.
      def reset_activation
        Y2Storage::Luks.reset_activation_infos
      end

      # Activates the devices.
      def activate
        callbacks = Callbacks::Activate.new(questions_client, logger)
        Y2Storage::StorageManager.instance.activate(callbacks)
        @activated = true
      end

      def probed?
        Y2Storage::StorageManager.instance.probed?
      end

      # Whether the current proposal was already calculated for the given product and config
      # (assuming the bootloader config has not changed).
      #
      # @param product_config_json [Hash]
      # @param config_json [Hash]
      #
      # @return [Boolean]
      def configured?(product_config_json, config_json)
        product_config.data == product_config_json && source_config_json == config_json
      end

      # Whether the current proposal was already calculated for the given bootloader config
      # (assuming the product and storage config have not changed).
      #
      # @param boot_config_json [Hash]
      # @return [Boolean]
      def configured_for_bootloader?(boot_config_json)
        # Check only the bootloader type since we know the rest of the bootloader configuration is
        # irrelevant (ie. does not influence the calculation of the storage setup).
        # Although formally it is a bit wrong since the manager should not know those details.
        bootloader_config.type == Y2Storage::BootloaderType.find(boot_config_json[:type])
      end

      # Proposed bootloader.
      #
      # @return [Hash, nil]
      def bootloader_proposal
        solve_bootloader
        bootloader.proposal
      end

      # Config model according to the JSON schema.
      #
      # The config model is generated only if all the config features are supported by the model.
      #
      # @return [Hash, nil] nil if there is no solved config or if the config model cannot be
      #   generated.
      def model_json
        return unless solved_config && ModelSupportChecker.new(solved_config).supported?

        ConfigConversions::ToModel.new(
          solved_config,
          product_config:    product_config,
          bootloader_config: solved_bootloader_config
        ).convert
      end

      # Solves a given model.
      #
      # @param model_json [Hash] Config model according to the JSON schema.
      # @return [Hash, nil] Solved config model or nil if the model cannot be solved yet.
      def solve_model(model_json)
        return unless storage_probed?

        config = ConfigConversions::FromModel.new(
          model_json,
          product_config:    product_config,
          bootloader_config: solved_bootloader_config,
          storage_system:    storage_system
        ).convert

        ConfigSolver.new(product_config, solved_bootloader_config, storage_system).solve(config)

        ConfigConversions::ToModel.new(
          config,
          product_config:    product_config,
          bootloader_config: solved_bootloader_config
        ).convert
      end

      # Converts the given config model to a config.
      #
      # @param model_json [Hash] Config model according to the JSON schema.
      # @return [Hash] Config according to the JSON schema.
      def convert_model(model_json)
        config = ConfigConversions::FromModel.new(
          model_json,
          product_config:    product_config,
          bootloader_config: solved_bootloader_config,
          storage_system:    storage_system
        ).convert

        { storage: ConfigConversions::ToJSON.new(config).convert }
      end

      # Probes the devices.
      def probe
        Y2Storage::StorageManager.instance.probe
      end

      # Configures storage.
      #
      # The bootloader and the storage configs are solved and checked before calculating the
      # proposal. The proposal is not calculated if there are issues in the configs.
      #
      # @param config_json [Hash, nil] Storage config according to the JSON schema. If nil, then
      #   the default configs are tried (see {#default_config_jsons}).
      # @return [Boolean] Whether storage was successfully configured.
      def configure(config_json = nil)
        @source_config_json = config_json
        solve_bootloader

        jsons = config_json ? [config_json] : default_config_jsons
        # Repeat the first config if everything fails.
        jsons << jsons.first if jsons.size > 1
        jsons.each do |json|
          calculate_proposal(json)
          break if proposal.success?
        end

        update_issues
        proposal.success?
      end

      # Commits the storage changes.
      #
      # @return [Boolean] true if the all actions were successful.
      def install
        callbacks = Callbacks::Commit.new(questions_client, logger: logger)

        client = Y2Storage::Clients::InstPrepdisk.new(commit_callbacks: callbacks)
        client.run == :next
      end

      # Performs the final steps on the target file system(s).
      def finish
        Finisher.new(logger, product_config, questions_client: questions_client).run
      end

      # Performs the final umount of system before reboot.
      def umount
        Umounter.new(logger).run
      end

      # Storage proposal manager
      #
      # @return [Storage::Proposal]
      def proposal
        @proposal ||= Proposal.new(storage_system, logger: logger)
      end

      # iSCSI manager
      #
      # @return [Storage::ISCSI::Manager]
      def iscsi
        @iscsi ||= ISCSI::Manager.new(logger: logger)
      end

      # Storage actions.
      #
      # @return [Array<Action>]
      def actions
        return [] unless Y2Storage::StorageManager.instance.probed?

        probed = Y2Storage::StorageManager.instance.probed
        staging = Y2Storage::StorageManager.instance.staging
        ActionsGenerator.new(probed, staging).generate
      end

      # Required packages for the used features.
      #
      # @return [Array<Y2Storage::Feature::Package>]
      def packages
        return [] unless proposal.success?

        packages = devicegraph.used_features.packages
        packages += iscsi_packages if need_iscsi?
        packages
      end

      # Changes the service's locale
      #
      # @param locale [String] new locale
      def configure_locale(locale)
        change_process_locale(locale)
      end

      # Issues from the system
      #
      # @return [Array<Issue>]
      def system_issues
        probing_issues + [candidate_devices_issue].compact
      end

      # Whether bootloader was probed.
      #
      # @return [Boolean]
      def bootloader_probed?
        bootloader.probed?
      end

      # Probes the available bootloaders.
      def probe_bootloader
        bootloader.probe
      end

      # Available bootloaders in the system.
      #
      # @ return [Array<Bootloader>]
      def available_bootloaders
        bootloader.available_bootloaders
      end

      # Current bootloader configuration
      #
      # @return [BootloaderConfig]
      def bootloader_config
        bootloader.config
      end

      # Updates the bootloader configuration
      #
      # @param config_json [Hash]
      def update_bootloader_config(config_json)
        bootloader.update_config(config_json)
      end

      # Configures the bootloader
      #
      # @see BootloaderManager#configure
      def configure_bootloader
        solve_bootloader
        bootloader.configure
      end

      # Installs the bootloader
      #
      # @see BootloaderManager#install
      def install_bootloader
        bootloader.install
      end

      # Required packages for bootloader.
      #
      # @return [Array<Y2Storage::Feature::Package>]
      def bootloader_packages
        bootloader.packages.map { |n| Y2Storage::Feature::Package.new(n) }
      end

    private

      # Solved bootloader config. The config is solved if it was not solved yet.
      #
      # @return [BootloaderConfig]
      def solved_bootloader_config
        solve_bootloader
        bootloader.solved_config
      end

      # Solves the bootloader config if it is not solved yet.
      def solve_bootloader
        bootloader.solve(product_config) unless bootloader.solved_config
      end

      PROPOSAL_ID = "storage_proposal"
      private_constant :PROPOSAL_ID

      # @return [Logger]
      attr_reader :logger

      # Issues of the solved storage config (see {#solved_config}).
      #
      # @return [Array<Issue>]
      attr_reader :config_issues

      # Packages required by iSCSI.
      #
      # @return [Array<<2Storage::Feature::Package>]
      def iscsi_packages
        ISCSI::Manager::PACKAGES.map { |n| Y2Storage::Feature::Package.new(n) }
      end

      # Whether iSCSI is needed in the target system.
      #
      # @return [Boolean]
      def need_iscsi?
        devicegraph.used_features.any? { |f| f.id == :UF_ISCSI }
      end

      # Staging devicegraph
      #
      # @return [Y2Storage::Devicegraph]
      def devicegraph
        Y2Storage::StorageManager.instance.staging
      end

      MAX_CONFIGS = 5
      private_constant :MAX_CONFIGS

      # Solves and checks the given config, and calculates the proposal if there are no issues.
      #
      # @param config_json [Hash] Config with the key :storage or :legacyAutoyastStorage.
      def calculate_proposal(config_json)
        @config_json = config_json
        @solved_config = nil
        @config_issues = []

        storage_json = config_json[:storage]
        autoyast_json = config_json[:legacyAutoyastStorage]
        raise "Invalid JSON config: #{config_json}" unless storage_json || autoyast_json

        return unless storage_probed?

        unsolved_config = solve_config(storage_json) if storage_json

        if issues_before_proposal?
          proposal.reset
        elsif storage_json
          # TODO: The proposal solves the config again, and a solved config cannot be solved again,
          # so it receives a copy of the unsolved config.
          proposal.calculate_agama(product_config, unsolved_config, solved_bootloader_config)
        else
          proposal.calculate_autoyast(product_config, autoyast_json, solved_bootloader_config)
        end
      end

      # Whether there are issues in the configs that prevent calculating the proposal.
      #
      # @return [Boolean]
      def issues_before_proposal?
        config_issues.any? || bootloader.issues.any?
      end

      # Solves and checks the given storage config.
      #
      # @param storage_json [Hash] Storage config according to the JSON schema.
      # @return [Storage::Config] Copy of the config before solving it.
      def solve_config(storage_json)
        config = ConfigConversions::FromJSON.new(
          storage_json,
          bootloader_config: solved_bootloader_config,
          default_paths:     product_config.default_paths,
          mandatory_paths:   product_config.mandatory_paths
        ).convert
        unsolved_config = config.copy

        ConfigSolver.new(product_config, solved_bootloader_config, storage_system).solve(config)

        @solved_config = config
        @config_issues = ConfigChecker.new(
          config, bootloader_config: solved_bootloader_config, product_config: product_config
        ).issues

        unsolved_config
      end

      # Default storage configs to try if no config is given.
      #
      # There is a config for each candidate device (up to {MAX_CONFIGS}). If there are BOSS
      # devices, then the installation is only tried in such devices. The candidate devices are
      # sorted, placing boot-optimized devices at the beginning and removable devices (like USB) at
      # the end.
      #
      # @return [Array<Hash>]
      def default_config_jsons
        candidate_devices.first(MAX_CONFIGS).map do |device|
          { storage: ConfigJSONGenerator.new(product_config, device: device).generate }
        end
      end

      # Candidate devices to use for configuring storage.
      #
      # @return [Array<Y2Storage::BlkDevice>]
      def candidate_devices
        candidates = storage_system.candidate_md_raids + storage_system.candidate_drives

        boss = candidates.select(&:boss?)
        return boss if boss.any?

        removable, rest = candidates.partition { |d| maybe_removable?(d) }
        rest + removable
      end

      # Whether the given device is potentially a removable device.
      #
      # It's not always possible to detect whether a given device is physically removable or not
      # (e.g., a fixed device may be connected to the USB bus or an SD card may be internal), but
      # this returns true if the device is suspicious enough so it's better to avoid it in the
      # automatic proposal if possible.
      #
      # @param device [Y2Storage::BlkDevice]
      # @return [boolean]
      def maybe_removable?(device)
        [:sd_card?, :usb?, :firewire?].any? do |method|
          device.respond_to?(method) && device.public_send(method)
        end
      end

      # @return [Boolean]
      def storage_probed?
        Y2Storage::StorageManager.instance.probed?
      end

      # Recalculates the list of issues
      def update_issues
        @issues = config_issues + bootloader.issues + proposal.issues
      end

      # Issues from the probing phase
      #
      # @return [Array<Issue>]
      def probing_issues
        y2storage_issues = Y2Storage::StorageManager.instance.raw_probed.probing_issues
        return [] if y2storage_issues.nil?

        y2storage_issues.map do |y2storage_issue|
          Issue.new(y2storage_issue.message, details: y2storage_issue.details)
        end
      end

      # Returns an issue if there is no candidate device for installation
      #
      # @return [Issue, nil]
      def candidate_devices_issue
        return if storage_system.candidate_devices.any?

        Issue.new(_("There is no suitable device for installation"))
      end

      # Returns the client to ask questions
      #
      # @return [Agama::HTTP::Clients::Questions]
      def questions_client
        @questions_client ||= Agama::HTTP::Clients::Questions.new(logger)
      end
    end
  end
end
