# Vendored from yast2-packager's src/modules/InstURL.rb.
# This is a permanent fork (see service/YaST2/README.md): the `yast2-packager` RPM cannot be a
# runtime dependency of Agama (it has a circular `Requires:` on `yast2-storage-ng`, which this
# whole vendoring effort exists to drop), so the one classic module actually needed from it is
# vendored here instead.
#
# DEVIATION FROM UPSTREAM: dropped the unused `Yast.import "CheckMedia"` call. Nothing in
# #installInf2Url (the only method actually called anywhere in Agama's closure - see
# service/YaST2/README.md) or any other method defined here references `CheckMedia`, and
# vendoring that whole separate module (itself with further dependencies) just to satisfy an
# unused import would be unnecessary bloat.

require "yast"

# Yast namespace
module Yast
  # Convert /etc/install.inf data to URL
  class InstURLClass < Module
    include Yast::Logger

    def main
      textdomain "packager"
      Yast.import "URL"

      @installInf2Url = nil
    end

    # Convert install.inf to a URL useable by the package manager
    #
    # Return an empty string if no repository URL has been defined.
    #
    # @param [String] _extra_dir append path to original URL
    # @return [String] new repository URL
    def installInf2Url(_extra_dir = "")
      return @installInf2Url unless @installInf2Url.nil?

      # In Agama there is no linuxrc /etc/install.inf ZyppRepoURL, so use the
      # fallback repository containing products information if present.
      log.info "No install URL specified through ZyppRepoURL"
      @installInf2Url = fallback_repo? ? fallback_repo_url.to_s : ""

      # escape spaces otherwise it would be invalid and rejected by libzypp
      @installInf2Url.gsub!(" ", "%20")

      log.info "Using install URL: #{URL.HidePassword(@installInf2Url)}"
      @installInf2Url
    end

    # Location of the fallback repository in the int-sys
    FALLBACK_REPO_PATH = "/var/lib/fallback-repo".freeze
    private_constant :FALLBACK_REPO_PATH

    # URL of the fallback repository, located in the int-sys, that is used to
    # get the products information when the NOREPO option has been passed to
    # the installer (fate#325482)
    #
    # @return [URI::Generic]
    def fallback_repo_url
      ::URI.parse("dir://#{FALLBACK_REPO_PATH}")
    end

    # Where there is a fallback repository in the int-sys
    #
    # @see #fallback_repo_url
    #
    # @return [Boolean]
    def fallback_repo?
      ::File.exist?(FALLBACK_REPO_PATH)
    end

    publish function: :installInf2Url, type: "string (string)"
  end

  InstURL = InstURLClass.new
  InstURL.main
end
