# frozen_string_literal: true

require "yast"

module UI
  # Base class for dialogs in Yast.
  # In Agama, UI dialogs are non-interactive no-ops (Agama provides its own web UI).
  class Dialog
    include Yast::Logger
    include Yast::I18n

    def self.run
      new.run
    end

    def run
      nil
    end
  end
end
