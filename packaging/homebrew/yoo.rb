class Yoo < Formula
  desc "Local CLI for project, Git, and development environment information"
  homepage "https://github.com/nihitdev/yo-cli"
  version "1.2.0"
  license "GPL-3.0-or-later"

  on_macos do
    on_arm do
      url "https://github.com/nihitdev/yo-cli/releases/download/v1.2.0/yoo-v1.2.0-macos-aarch64.tar.gz"
      sha256 "4c5de83e8d82c132879a060315d30b6862b1b89b8c856d043f13c93ba5c83548"
    end
  end

  on_linux do
    on_intel do
      url "https://github.com/nihitdev/yo-cli/releases/download/v1.2.0/yoo-v1.2.0-linux-x86_64.tar.gz"
      sha256 "838282d5b4d13293922c93825774f745bbbd211a55fd3a7cea4c52fcd1397603"
    end
  end

  def install
    bin.install "yoo"
    generate_completions_from_executable(bin/"yoo", "completions", shells: [:bash, :zsh, :fish], shell_parameter_format: :arg)
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/yoo --version")
  end
end
