class Anvil < Formula
  desc "Command-line utility"
  homepage "https://forge.akinus21.com/akinus/anvil"
  url "https://forge.akinus21.com/akinus/anvil/releases/download/v0.0.50/anvil"
  version "0.0.50"
  sha256 "0c8d6d1411350216a20a4d40abfa91352a1dc088c932042ae61a95215a20b5a1"
  license "MIT"

  bottle do
    rebuild 1
    root_url "https://forge.akinus21.com/akinus/anvil/releases/download/v0.0.50"
    sha256 cellar: :any_skip_relocation, x86_64_linux: "f671774e275a11d402d6bc69055568c3f8be341798a72d962c95bc35a3438a6d"
    sha256 cellar: :any_skip_relocation, arm64_linux:  "59bc523019b218e5cb6d3285cb6d21851b644f7247513ffff6e0812a05be9e18"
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
