# frozen_string_literal: true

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
# File:  modules/Installation.ycp
# Package:  Installation
# Summary:  Installation data
# Authors:  Lukas Ocilka <locilka@suse.cz>
#
# $Id$
#
# Module to store and provide data of installation process.

require "yast"
require "fileutils"

module Yast
  class InstallationClass < Module
    # usual mountpoint for the source (i.e. CD)
    SOURCEDIR = "/run/YaST2/mount".freeze

    def main
      Yast.import "Stage"

      # current scr handle
      @scr_handle = 0

      # Usual mountpoint for the destination.
      @destdir = "/"

      # Usual mountpoint for the destination seen from the (default) SCR. It's
      # set to "/" when the SCR is restarted in the target system.
      @scr_destdir = "/"

      Installation()
    end

    def Installation
      if Stage.initial
        @destdir = "/mnt"
        @scr_destdir = "/mnt"
      elsif WFM.scr_chrooted?
        @destdir = WFM.scr_root
        @scr_destdir = WFM.scr_root
      end

      nil
    end

    # how we were booted (the type of the installation medium)
    def boot
      "cd"
    end

    # Gets directory suitable for source mount. It ensures that directory exists.
    # It does not ensure unmounting previous content.
    #
    # @return [String]
    def sourcedir
      ::FileUtils.mkdir_p(SOURCEDIR) unless ::File.exist?(SOURCEDIR)

      SOURCEDIR
    end

    def mountlog
      "/var/log/YaST2/y2logMount"
    end

    publish variable: :scr_handle, type: "integer"
    publish variable: :destdir, type: "string"
    publish variable: :scr_destdir, type: "string"
    publish function: :Installation, type: "void ()"
    publish function: :boot, type: "string ()"
    publish function: :sourcedir, type: "string ()"
    publish function: :mountlog, type: "string ()"
  end

  Installation = InstallationClass.new
  Installation.main
end
