# frozen_string_literal: true

# ***************************************************************************
#
# Copyright (c) 2002 - 2014 Novell, Inc.
# All Rights Reserved.
#
# This program is free software; you can redistribute it and/or
# modify it under the terms of version 2 of the GNU General Public License as
# published by the Free Software Foundation.
#
# This program is distributed in the hope that it will be useful,
# but WITHOUT ANY WARRANTY; without even the implied warranty of
# MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.   See the
# GNU General Public License for more details.
#
# You should have received a copy of the GNU General Public License
# along with this program; if not, contact Novell, Inc.
#
# To contact Novell about this file by physical or electronic mail,
# you may find current contact information at www.novell.com
#
# ***************************************************************************
# File:    modules/ProductFeatures.ycp
# Package: installation
# Summary: Product features
# Authors: Anas Nashif <nashif@suse.de>
#          Jiri Srain <jsrain@suse.cz>
#
require "yast"

module Yast
  class ProductFeaturesClass < Module
    def main
      textdomain "base"

      # Map of all features
      @features = nil

      # Default values for features
      # two-level map, section_name -> [ feature -> value ]
      @defaults = {
        "globals"      => {
          "additional_kernel_parameters" => "",
          "boot_timeout"                 => 8,
          "disable_os_prober"            => false,
          "enable_systemd_boot"          => false,
          "preferred_bootloader"         => "",
          "cpu_mitigations"              => "auto"
        },
        "partitioning" => {
          "use_flexible_partitioning"    => false,
          "flexible_partitioning"        => {},
          "vm_keep_unpartitioned_region" => false
        }
      }
    end

    # Initialize default values of features
    # @param [Boolean] force drop all settings which were set before
    def InitFeatures(force)
      return if @features && !force

      @features = deep_copy(@defaults)

      nil
    end

    # Get a complete section for evaluation
    # @param [String] section_name name of the section
    # @return [Hash] map key->value, options in the section
    def GetSection(section_name)
      InitFeatures(false)
      Ops.get(@features, section_name, {})
    end

    # Initialize the features structure if needed
    def InitIfNeeded
      InitFeatures(false)

      nil
    end

    # Get value of a feature
    # @param [String] section section of the feature
    # @param [String] feature feature name
    # @return [Object] the feature value, "" if not found
    def GetFeature(section, feature)
      InitIfNeeded()
      ret = Ops.get(@features, [section, feature])
      ret = "" if ret.nil?
      deep_copy(ret)
    end

    # Get value of a feature as String
    # @param [String] section section of the feature
    # @param [String] feature feature name
    # @return [String] the feature value, "" if not found
    def GetStringFeature(section, feature)
      value = GetFeature(section, feature)

      case value
      when ::String
        value
      when true, false
        value ? "yes" : "no"
      else
        Builtins.sformat("%1", value)
      end
    end

    # Get value of a feature as Boolean
    # @param [String] section section of the feature
    # @param [String] feature feature name
    # @return [Boolean] the feature value
    def GetBooleanFeature(section, feature)
      value = GetFeature(section, feature)
      return value if Ops.is_boolean?(value)

      Ops.is_string?(value) && Builtins.tolower(Convert.to_string(value)) == "yes"
    end

    # Get value of a feature as Integer
    # @param [String] section section of the feature
    # @param [String] feature feature name
    # @return [Integer, nil] the feature value, nil if not found
    def GetIntegerFeature(section, feature)
      value = GetFeature(section, feature)
      if Ops.is_integer?(value)
        value
      elsif Ops.is_string?(value)
        Builtins.tointeger(Convert.to_string(value))
      end
    end

    # Exports the current set of ProductFeatures
    # @return [Hash <String, Hash{String => Object>}] features
    def Export
      deep_copy(@features)
    end

    # Imports product features
    # @param [Hash] import_settings features
    def Import(import_settings)
      @features = deep_copy(import_settings)

      nil
    end

    publish function: :GetStringFeature, type: "string (string, string)"
    publish function: :GetSection, type: "map <string, any> (string)"
    publish function: :InitIfNeeded, type: "void ()"
    publish function: :GetFeature, type: "any (string, string)"
    publish function: :GetBooleanFeature, type: "boolean (string, string)"
    publish function: :GetIntegerFeature, type: "integer (string, string)"
    publish function: :Export, type: "map <string, map <string, any>> ()"
    publish function: :Import, type: "void (map <string, map <string, any>>)"
  end

  ProductFeatures = ProductFeaturesClass.new
  ProductFeatures.main
end
