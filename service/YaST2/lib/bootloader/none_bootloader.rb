# frozen_string_literal: true

require "yast"

require "bootloader/bootloader_base"

module Bootloader
  # Represents when bootloader want user manage itself
  class NoneBootloader < BootloaderBase
    include Yast::I18n
    def summary(simple_mode: false)
      textdomain "bootloader"

      [_("Do not install any boot loader")]
    end

    def name
      "none"
    end

    def packages
      # explicitly empty as it is often used with network bootstrapping
      # so no bootloader related packages is needed, including dracut
      []
    end
  end
end
