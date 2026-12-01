use strict;
use warnings;
use DynaLoader;

my ($library) = @ARGV;
my $streamer = $$;
my $watchdog = fork();
die "fork failed: $!\n" unless defined $watchdog;

if ($watchdog == 0) {
  close STDOUT;
  close STDERR;
  my $chunk;
  1 while sysread(STDIN, $chunk, 1);
  kill 'TERM', $streamer;
  exit 0;
}

my $handle = DynaLoader::dl_load_file($library, 0)
  or die "failed to load $library: " . DynaLoader::dl_error() . "\n";
my $symbol = DynaLoader::dl_find_symbol($handle, "adapter_stream")
  or die "adapter_stream not found in $library\n";
DynaLoader::dl_install_xsub("main::adapter_stream", $symbol);
adapter_stream();
