# Print an optspec for argparse to handle cmd's options that are independent of any subcommand.
function __fish_tclock_global_optspecs
	string join \n c/color= s/size= theme= list-themes h/help
end

function __fish_tclock_needs_command
	# Figure out if the current invocation already has a command.
	set -l cmd (commandline -opc)
	set -e cmd[1]
	argparse -s (__fish_tclock_global_optspecs) -- $cmd 2>/dev/null
	or return
	if set -q argv[1]
		# Also print the command, so this can be used to figure out what it is.
		echo $argv[1]
		return 1
	end
	return 0
end

function __fish_tclock_using_subcommand
	set -l cmd (__fish_tclock_needs_command)
	test -z "$cmd"
	and return 1
	contains -- $cmd[1] $argv
end

complete -c tclock -n "__fish_tclock_needs_command" -s c -l color -d 'Foreground color of the clock, possible values are: a) Any one of: Black, Red, Green, Yellow, Blue, Magenta, Cyan, Gray, DarkGray, LightRed, LightGreen, LightYellow, LightBlue, LightMagenta, LightCyan, White. b) Hexadecimal color code: #RRGGBB' -r
complete -c tclock -n "__fish_tclock_needs_command" -s s -l size -d 'Size of the clock, should be a positive integer (>=1)' -r
complete -c tclock -n "__fish_tclock_needs_command" -l theme -d 'Initial clock/widget theme, for example "default", "evangelion", or "nerv", plus anything registered in theme.toml. Falls back to TCLOCK_WIDGET_THEME, the last Shift+T selection, then config' -r
complete -c tclock -n "__fish_tclock_needs_command" -l list-themes -d 'Print every theme name this binary can render, built-in and registered, then exit'
complete -c tclock -n "__fish_tclock_needs_command" -s h -l help -d 'Print help'
complete -c tclock -n "__fish_tclock_needs_command" -f -a "clock" -d 'The clock mode displays the current time, the default mode'
complete -c tclock -n "__fish_tclock_needs_command" -f -a "timer" -d 'The timer mode displays the remaining time until the timer is finished'
complete -c tclock -n "__fish_tclock_needs_command" -f -a "stopwatch" -d 'The stopwatch mode displays the elapsed time since it was started'
complete -c tclock -n "__fish_tclock_needs_command" -f -a "countdown" -d 'The countdown timer mode shows the duration to a specific time'
complete -c tclock -n "__fish_tclock_needs_command" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c tclock -n "__fish_tclock_using_subcommand clock" -s z -l timezone -d 'Custom timezone, for example "America/New_York"; uses the local timezone if not specified' -r
complete -c tclock -n "__fish_tclock_using_subcommand clock" -s D -l no-date -d 'Do not show date'
complete -c tclock -n "__fish_tclock_using_subcommand clock" -s S -l no-seconds -d 'Do not show seconds'
complete -c tclock -n "__fish_tclock_using_subcommand clock" -s m -l millis -d 'Show fractional seconds'
complete -c tclock -n "__fish_tclock_using_subcommand clock" -s h -l help -d 'Print help'
complete -c tclock -n "__fish_tclock_using_subcommand timer" -s d -l duration -d 'Initial duration for timer, value can be 10s for 10 seconds, 1m for 1 minute, etc. Also accepts multiple duration values and runs the timers sequentially, eg. 25m 5m' -r
complete -c tclock -n "__fish_tclock_using_subcommand timer" -s t -l title -d 'Set the title for the timer; accepts multiple titles corresponding to each duration' -r
complete -c tclock -n "__fish_tclock_using_subcommand timer" -s e -l execute -d 'Command to run when the timer ends' -r
complete -c tclock -n "__fish_tclock_using_subcommand timer" -s r -l repeat -d 'Restart the timer when timer is over'
complete -c tclock -n "__fish_tclock_using_subcommand timer" -s M -l no-millis -d 'Hide fractional seconds'
complete -c tclock -n "__fish_tclock_using_subcommand timer" -s P -l paused -d 'Start the timer paused'
complete -c tclock -n "__fish_tclock_using_subcommand timer" -s Q -l quit -d 'Auto quit when time is up'
complete -c tclock -n "__fish_tclock_using_subcommand timer" -s h -l help -d 'Print help'
complete -c tclock -n "__fish_tclock_using_subcommand stopwatch" -s h -l help -d 'Print help'
complete -c tclock -n "__fish_tclock_using_subcommand countdown" -s t -l time -d 'The target time to countdown to, eg. "2023-01-01", "20:00", "2022-12-25 20:00:00" or "2022-12-25T20:00:00-04:00"' -r
complete -c tclock -n "__fish_tclock_using_subcommand countdown" -s T -l title -d 'Title or description for countdown show in header' -r
complete -c tclock -n "__fish_tclock_using_subcommand countdown" -s c -l continue -d 'Continue counting down after passing the target time'
complete -c tclock -n "__fish_tclock_using_subcommand countdown" -s r -l reverse -d 'Reverse the countdown, a.k.a. countup'
complete -c tclock -n "__fish_tclock_using_subcommand countdown" -s m -l millis -d 'Show fractional seconds'
complete -c tclock -n "__fish_tclock_using_subcommand countdown" -s h -l help -d 'Print help'
complete -c tclock -n "__fish_tclock_using_subcommand help; and not __fish_seen_subcommand_from clock timer stopwatch countdown help" -f -a "clock" -d 'The clock mode displays the current time, the default mode'
complete -c tclock -n "__fish_tclock_using_subcommand help; and not __fish_seen_subcommand_from clock timer stopwatch countdown help" -f -a "timer" -d 'The timer mode displays the remaining time until the timer is finished'
complete -c tclock -n "__fish_tclock_using_subcommand help; and not __fish_seen_subcommand_from clock timer stopwatch countdown help" -f -a "stopwatch" -d 'The stopwatch mode displays the elapsed time since it was started'
complete -c tclock -n "__fish_tclock_using_subcommand help; and not __fish_seen_subcommand_from clock timer stopwatch countdown help" -f -a "countdown" -d 'The countdown timer mode shows the duration to a specific time'
complete -c tclock -n "__fish_tclock_using_subcommand help; and not __fish_seen_subcommand_from clock timer stopwatch countdown help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
