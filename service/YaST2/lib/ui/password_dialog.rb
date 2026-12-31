# frozen_string_literal: true

# Copyright (c) [2020-2026] SUSE LLC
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

require "ui/dialog"

module UI
  # Dialog that asks for password. It returns String password or nil if aborted.
  # In Agama, this is monkey-patched by report_patching.rb to ask via HTTP QuestionWithPassword.
  class PasswordDialog < UI::Dialog
    attr_reader :label, :confirm

    # @param label [String] intention of password e.g. "Encrypted autoyast profile."
    # @param confirm [Boolean] if double password entry is required.
    def initialize(label, confirm: false)
      @label = label
      @confirm = confirm
    end

    def run
      nil
    end
  end
end
