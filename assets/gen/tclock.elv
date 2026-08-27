
use builtin;
use str;

set edit:completion:arg-completer[tclock] = {|@words|
    fn spaces {|n|
        builtin:repeat $n ' ' | str:join ''
    }
    fn cand {|text desc|
        edit:complex-candidate $text &display=$text' '(spaces (- 14 (wcswidth $text)))$desc
    }
    var command = 'tclock'
    for word $words[1..-1] {
        if (str:has-prefix $word '-') {
            break
        }
        set command = $command';'$word
    }
    var completions = [
        &'tclock'= {
            cand -c 'Foreground color of the clock, possible values are: a) Any one of: Black, Red, Green, Yellow, Blue, Magenta, Cyan, Gray, DarkGray, LightRed, LightGreen, LightYellow, LightBlue, LightMagenta, LightCyan, White. b) Hexadecimal color code: #RRGGBB'
            cand --color 'Foreground color of the clock, possible values are: a) Any one of: Black, Red, Green, Yellow, Blue, Magenta, Cyan, Gray, DarkGray, LightRed, LightGreen, LightYellow, LightBlue, LightMagenta, LightCyan, White. b) Hexadecimal color code: #RRGGBB'
            cand -s 'Size of the clock, should be a positive integer (>=1)'
            cand --size 'Size of the clock, should be a positive integer (>=1)'
            cand --theme 'Initial clock/widget theme, for example "default", "evangelion", or "nerv", plus anything registered in theme.toml. Falls back to TCLOCK_WIDGET_THEME, the last Shift+T selection, then config'
            cand --list-themes 'Print every theme name this binary can render, built-in and registered, then exit'
            cand -h 'Print help'
            cand --help 'Print help'
            cand clock 'The clock mode displays the current time, the default mode'
            cand timer 'The timer mode displays the remaining time until the timer is finished'
            cand stopwatch 'The stopwatch mode displays the elapsed time since it was started'
            cand countdown 'The countdown timer mode shows the duration to a specific time'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'tclock;clock'= {
            cand -z 'Custom timezone, for example "America/New_York"; uses the local timezone if not specified'
            cand --timezone 'Custom timezone, for example "America/New_York"; uses the local timezone if not specified'
            cand -D 'Do not show date'
            cand --no-date 'Do not show date'
            cand -S 'Do not show seconds'
            cand --no-seconds 'Do not show seconds'
            cand -m 'Show fractional seconds'
            cand --millis 'Show fractional seconds'
            cand -h 'Print help'
            cand --help 'Print help'
        }
        &'tclock;timer'= {
            cand -d 'Initial duration for timer, value can be 10s for 10 seconds, 1m for 1 minute, etc. Also accepts multiple duration values and runs the timers sequentially, eg. 25m 5m'
            cand --duration 'Initial duration for timer, value can be 10s for 10 seconds, 1m for 1 minute, etc. Also accepts multiple duration values and runs the timers sequentially, eg. 25m 5m'
            cand -t 'Set the title for the timer; accepts multiple titles corresponding to each duration'
            cand --title 'Set the title for the timer; accepts multiple titles corresponding to each duration'
            cand -e 'Command to run when the timer ends'
            cand --execute 'Command to run when the timer ends'
            cand -r 'Restart the timer when timer is over'
            cand --repeat 'Restart the timer when timer is over'
            cand -M 'Hide fractional seconds'
            cand --no-millis 'Hide fractional seconds'
            cand -P 'Start the timer paused'
            cand --paused 'Start the timer paused'
            cand -Q 'Auto quit when time is up'
            cand --quit 'Auto quit when time is up'
            cand -h 'Print help'
            cand --help 'Print help'
        }
        &'tclock;stopwatch'= {
            cand -h 'Print help'
            cand --help 'Print help'
        }
        &'tclock;countdown'= {
            cand -t 'The target time to countdown to, eg. "2023-01-01", "20:00", "2022-12-25 20:00:00" or "2022-12-25T20:00:00-04:00"'
            cand --time 'The target time to countdown to, eg. "2023-01-01", "20:00", "2022-12-25 20:00:00" or "2022-12-25T20:00:00-04:00"'
            cand -T 'Title or description for countdown show in header'
            cand --title 'Title or description for countdown show in header'
            cand -c 'Continue counting down after passing the target time'
            cand --continue 'Continue counting down after passing the target time'
            cand -r 'Reverse the countdown, a.k.a. countup'
            cand --reverse 'Reverse the countdown, a.k.a. countup'
            cand -m 'Show fractional seconds'
            cand --millis 'Show fractional seconds'
            cand -h 'Print help'
            cand --help 'Print help'
        }
        &'tclock;help'= {
            cand clock 'The clock mode displays the current time, the default mode'
            cand timer 'The timer mode displays the remaining time until the timer is finished'
            cand stopwatch 'The stopwatch mode displays the elapsed time since it was started'
            cand countdown 'The countdown timer mode shows the duration to a specific time'
            cand help 'Print this message or the help of the given subcommand(s)'
        }
        &'tclock;help;clock'= {
        }
        &'tclock;help;timer'= {
        }
        &'tclock;help;stopwatch'= {
        }
        &'tclock;help;countdown'= {
        }
        &'tclock;help;help'= {
        }
    ]
    $completions[$command]
}
