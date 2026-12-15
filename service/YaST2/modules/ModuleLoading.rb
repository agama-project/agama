# ***************************************************************************
#
# Copyright (c) 2002 - 2012 Novell, Inc.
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
# Module:    ModuleLoading.ycp
#
# Authors:    Klaus Kaempf <kkaempf@suse.de> (initial)
#
# Purpose:
# This module does all module loading stuff.
#
# $Id$
require "yast"

module Yast
  class ModuleLoadingClass < Module
    def main
      textdomain "base"

      Yast.import "Mode"

      # Cache for MarkedAsBroken
      @broken_modules = nil
    end

    # Is the module marked as broken in install.inf? (BrokenModules)
    # #97655
    # @param [String] mod module
    # @return broken?
    def MarkedAsBroken(mod)
      if @broken_modules.nil?
        bms = Convert.to_string(
          SCR.Read(path(".etc.install_inf.BrokenModules"))
        )
        bms = "" if bms.nil?
        @broken_modules = Builtins.splitstring(bms, " ")
      end

      Builtins.contains(@broken_modules, mod)
    end

    # @param [String] modulename
    # @param [String] moduleargs
    # @param [String] vendorname
    # @param [String] devicename
    # @param [Boolean] ask_before_loading
    # @param [Boolean] with_modprobe
    #
    # @return [Symbol]:  `dont  user choose *not* to load module
    #      `ok  module loaded ok
    #      `fail  module loading failed
    #
    # load a module if not already loaded by linuxrc

    def Load(modulename, moduleargs, vendorname, devicename, ask_before_loading, with_modprobe)
      if modulename != "" && !Mode.test
        # always look whether the module is already loaded
        loaded_modules = Convert.to_map(SCR.Read(path(".proc.modules")))
        if Ops.greater_than(
          Builtins.size(Ops.get_map(loaded_modules, modulename, {})),
          0
        )
          # already loaded
          return :ok
        end

        # #97655
        if MarkedAsBroken(modulename)
          Builtins.y2milestone("In BrokenModules, skipping: %1", modulename)
          return :dont
        end
      end

      load_success = if with_modprobe
        Convert.to_boolean(
          SCR.Execute(path(".target.modprobe"), modulename, moduleargs)
        )
      else
        Convert.to_boolean(
          SCR.Execute(path(".target.insmod"), modulename, moduleargs)
        )
      end
      load_success = false if load_success.nil?

      Builtins.y2milestone(
        "Loaded module %1 %2 %3",
        modulename,
        moduleargs,
        load_success ? "Ok" : "Failed"
      )

      load_success ? :ok : :fail
    end

    publish function: :Load, type: "symbol (string, string, string, string, boolean, boolean)"
  end

  ModuleLoading = ModuleLoadingClass.new
  ModuleLoading.main
end
