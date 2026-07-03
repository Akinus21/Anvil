class Anvil < Formula
  desc "Command-line utility"
  homepage "https://forge.akinus21.com/akinus/anvil"
  url "https://forge.akinus21.com/akinus/anvil/releases/download/v0.0.45/anvil"
  version "0.0.45"
  sha256 "f34de420aa030bb2cd2358260ee49c83656c615aad2650eba7a828def17ff164"
  license "MIT"

  bottle do
    rebuild 1
    root_url "https://forge.akinus21.com/akinus/anvil/releases/download/v0.0.45"
    sha256 cellar: :any_skip_relocation, x86_64_linux: "f1116918892221283c7556f922e2470b7668c8634d979d8976fd9a86f8855ca2"
    sha256 cellar: :any_skip_relocation, arm64_linux:  "8e6ebcd163e84c55b8c352cdd9711df2651eb02dd1fcb605d65555774a238f4e"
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
