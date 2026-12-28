# frozen_string_literal: true

# Copyright (c) [2016-2026] SUSE LLC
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

module Yast2
  # Class responsible for showing popups.
  # In Agama, all UI calls are non-interactive; popups are logged and return default values.
  # During AutoYaST profile fetch, report_patching.rb monkey-patches this to ask via HTTP questions.
  class Popup
    class << self
      include Yast::I18n
      include Yast::Logger

      # Log the popup and return the default button answer.
      #
      # @param [String] message
      # @param [String] details
      # @param [String] headline
      # @param [Integer] timeout
      # @param [Symbol] focus
      # @param [Symbol, Hash] buttons
      # @param [Boolean] richtext
      # @param [Symbol] style
      # @return [Symbol] button id chosen
      def show(message, details: "", headline: "", timeout: 0, focus: nil, buttons: :ok, richtext: false, style: :notice)
        prefix = headline.to_s.empty? ? "" : "[#{headline}] "
        log.info("Popup #{prefix}#{message}")
        log.info("Popup details: #{details}") unless details.to_s.empty?

        case buttons
        when :ok then :ok
        when :yes_no then focus == :no ? :no : :yes
        when :continue_cancel then focus == :cancel ? :cancel : :continue
        when Hash then focus || buttons.keys.first || :ok
        else :ok
        end
      end
    end
  end
end
