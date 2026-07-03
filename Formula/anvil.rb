class Anvil < Formula
  desc "Command-line utility"
  homepage "https://forge.akinus21.com/akinus/anvil"
  url "https://forge.akinus21.com/akinus/anvil/releases/download/v0.0.44/anvil"
  version "0.0.44"
  sha256 "4f88735b1ae503bff9165d72024a9acf763c8be5ae753933c77fd5608f8f1e95"
  license "MIT"

  bottle do
    rebuild 1
    root_url "https://forge.akinus21.com/akinus/anvil/releases/download/v0.0.44"
    sha256 cellar: :any_skip_relocation, x86_64_linux: "71a07238a102d4f41e8c61cbe5e20aa8297ba248f8040255634f94f1dfa0c866"
    sha256 cellar: :any_skip_relocation, arm64_linux:  "0a619c65e199205b20befa42fd3288cf902aa2ca962b0e35acd89bb6af25e506"
  end

  def install
    bin.install "anvil"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/anvil --version")
  end
end
