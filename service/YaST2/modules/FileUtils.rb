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
# File:        modules/FileUtils.ycp
# Package:     YaST2
# Authors:     Lukas Ocilka <lukas.ocilka@suse.cz>
# Summary:     Module for getting information about files and directories.
#    Their types and sizes and functions for checking, creating and
#    removing them.
# Flags:  Stable
#
# $Id$
require "yast"

module Yast
  class FileUtilsClass < Module
    def main
      textdomain "base"
    end

    # Function which determines if the requested file/directory exists.
    #
    # @return  true if exists
    # @param  string file name
    #
    # @example
    #  FileUtils::Exists ("/tmp") -> true
    #  FileUtils::Exists ("/var/log/messages") -> true
    #  FileUtils::Exists ("/does-not-exist") -> false
    def Exists(target)
      info = Convert.to_map(SCR.Read(path(".target.stat"), target))

      return true if info != {}

      false
    end

    # Function which determines if the requested file/directory is a directory
    # or it is a link to a directory.
    #
    # @return  true if it is a directory, nil if doesn't exist
    # @param  string file name
    #
    # @example
    #  FileUtils::IsDirectory ("/var") -> true
    #  FileUtils::IsDirectory ("/var/log/messages") -> false
    #  FileUtils::IsDirectory ("/does-not-exist") -> nil
    def IsDirectory(target)
      info = Convert.to_map(SCR.Read(path(".target.stat"), target))
      defaultv = (info != {}) ? false : nil

      Ops.get_boolean(info, "isdir", defaultv)
    end

    # Function which determines if the requested file/directory is a link.
    #
    # @return  true if it is a link, nil if doesn't exist
    # @param  string file name
    def IsLink(target)
      info = Convert.to_map(SCR.Read(path(".target.lstat"), target))
      defaultv = (info != {}) ? false : nil

      Ops.get_boolean(info, "islink", defaultv)
    end

    publish function: :Exists, type: "boolean (string)"
    publish function: :IsDirectory, type: "boolean (string)"
    publish function: :IsLink, type: "boolean (string)"
  end

  FileUtils = FileUtilsClass.new
  FileUtils.main
end
