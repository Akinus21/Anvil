class Anvil < Formula
  desc "Command-line utility"
  homepage "https://forge.akinus21.com/akinus/anvil"
  url "https://forge.akinus21.com/akinus/anvil/releases/download/v0.0.48/anvil"
  version "0.0.48"
  sha256 "818cb30ffa655866df12a798d5b935752d09279a024bf60a7b67f44026d5fff3"
  license "MIT"

  bottle do
    rebuild 1
    root_url "https://forge.akinus21.com/akinus/anvil/releases/download/v0.0.48"
    sha256 cellar: :any_skip_relocation, x86_64_linux: "516781040da1dbf699a830fe4201e2b68da4ed99be80d6f6f6aeab3db0438f6f"
    sha256 cellar: :any_skip_relocation, arm64_linux:  "c4b4fc26c84ad9093ad0a56cbae58aab50ae89fd7ffaef06750ebfafd10b7040"
  end

  def install
    bin.install "anvil"
  end

  def post_install
    # Create config directory
    (etc/"anvil").mkpath

    # Create data directory with plugins subdirectory
    (var/"share/anvil/plugins").mkpath

    # Create symlink in ~/.local/bin for quick access
    ( HOMEBREW_PREFIX/"local/bin" ).mkpath
    ln_sf bin/"anvil", HOMEBREW_PREFIX/"local/bin/anv"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/anvil --version")
  end
end
