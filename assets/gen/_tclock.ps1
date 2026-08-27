
using namespace System.Management.Automation
using namespace System.Management.Automation.Language

Register-ArgumentCompleter -Native -CommandName 'tclock' -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)

    $commandElements = $commandAst.CommandElements
    $command = @(
        'tclock'
        for ($i = 1; $i -lt $commandElements.Count; $i++) {
            $element = $commandElements[$i]
            if ($element -isnot [StringConstantExpressionAst] -or
                $element.StringConstantType -ne [StringConstantType]::BareWord -or
                $element.Value.StartsWith('-') -or
                $element.Value -eq $wordToComplete) {
                break
        }
        $element.Value
    }) -join ';'

    $completions = @(switch ($command) {
        'tclock' {
            [CompletionResult]::new('-c', '-c', [CompletionResultType]::ParameterName, 'Foreground color of the clock, possible values are: a) Any one of: Black, Red, Green, Yellow, Blue, Magenta, Cyan, Gray, DarkGray, LightRed, LightGreen, LightYellow, LightBlue, LightMagenta, LightCyan, White. b) Hexadecimal color code: #RRGGBB')
            [CompletionResult]::new('--color', '--color', [CompletionResultType]::ParameterName, 'Foreground color of the clock, possible values are: a) Any one of: Black, Red, Green, Yellow, Blue, Magenta, Cyan, Gray, DarkGray, LightRed, LightGreen, LightYellow, LightBlue, LightMagenta, LightCyan, White. b) Hexadecimal color code: #RRGGBB')
            [CompletionResult]::new('-s', '-s', [CompletionResultType]::ParameterName, 'Size of the clock, should be a positive integer (>=1)')
            [CompletionResult]::new('--size', '--size', [CompletionResultType]::ParameterName, 'Size of the clock, should be a positive integer (>=1)')
            [CompletionResult]::new('--theme', '--theme', [CompletionResultType]::ParameterName, 'Initial clock/widget theme, for example "default", "evangelion", or "nerv", plus anything registered in theme.toml. Falls back to TCLOCK_WIDGET_THEME, the last Shift+T selection, then config')
            [CompletionResult]::new('--list-themes', '--list-themes', [CompletionResultType]::ParameterName, 'Print every theme name this binary can render, built-in and registered, then exit')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('clock', 'clock', [CompletionResultType]::ParameterValue, 'The clock mode displays the current time, the default mode')
            [CompletionResult]::new('timer', 'timer', [CompletionResultType]::ParameterValue, 'The timer mode displays the remaining time until the timer is finished')
            [CompletionResult]::new('stopwatch', 'stopwatch', [CompletionResultType]::ParameterValue, 'The stopwatch mode displays the elapsed time since it was started')
            [CompletionResult]::new('countdown', 'countdown', [CompletionResultType]::ParameterValue, 'The countdown timer mode shows the duration to a specific time')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'tclock;clock' {
            [CompletionResult]::new('-z', '-z', [CompletionResultType]::ParameterName, 'Custom timezone, for example "America/New_York"; uses the local timezone if not specified')
            [CompletionResult]::new('--timezone', '--timezone', [CompletionResultType]::ParameterName, 'Custom timezone, for example "America/New_York"; uses the local timezone if not specified')
            [CompletionResult]::new('-D', '-D ', [CompletionResultType]::ParameterName, 'Do not show date')
            [CompletionResult]::new('--no-date', '--no-date', [CompletionResultType]::ParameterName, 'Do not show date')
            [CompletionResult]::new('-S', '-S ', [CompletionResultType]::ParameterName, 'Do not show seconds')
            [CompletionResult]::new('--no-seconds', '--no-seconds', [CompletionResultType]::ParameterName, 'Do not show seconds')
            [CompletionResult]::new('-m', '-m', [CompletionResultType]::ParameterName, 'Show fractional seconds')
            [CompletionResult]::new('--millis', '--millis', [CompletionResultType]::ParameterName, 'Show fractional seconds')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            break
        }
        'tclock;timer' {
            [CompletionResult]::new('-d', '-d', [CompletionResultType]::ParameterName, 'Initial duration for timer, value can be 10s for 10 seconds, 1m for 1 minute, etc. Also accepts multiple duration values and runs the timers sequentially, eg. 25m 5m')
            [CompletionResult]::new('--duration', '--duration', [CompletionResultType]::ParameterName, 'Initial duration for timer, value can be 10s for 10 seconds, 1m for 1 minute, etc. Also accepts multiple duration values and runs the timers sequentially, eg. 25m 5m')
            [CompletionResult]::new('-t', '-t', [CompletionResultType]::ParameterName, 'Set the title for the timer; accepts multiple titles corresponding to each duration')
            [CompletionResult]::new('--title', '--title', [CompletionResultType]::ParameterName, 'Set the title for the timer; accepts multiple titles corresponding to each duration')
            [CompletionResult]::new('-e', '-e', [CompletionResultType]::ParameterName, 'Command to run when the timer ends')
            [CompletionResult]::new('--execute', '--execute', [CompletionResultType]::ParameterName, 'Command to run when the timer ends')
            [CompletionResult]::new('-r', '-r', [CompletionResultType]::ParameterName, 'Restart the timer when timer is over')
            [CompletionResult]::new('--repeat', '--repeat', [CompletionResultType]::ParameterName, 'Restart the timer when timer is over')
            [CompletionResult]::new('-M', '-M ', [CompletionResultType]::ParameterName, 'Hide fractional seconds')
            [CompletionResult]::new('--no-millis', '--no-millis', [CompletionResultType]::ParameterName, 'Hide fractional seconds')
            [CompletionResult]::new('-P', '-P ', [CompletionResultType]::ParameterName, 'Start the timer paused')
            [CompletionResult]::new('--paused', '--paused', [CompletionResultType]::ParameterName, 'Start the timer paused')
            [CompletionResult]::new('-Q', '-Q ', [CompletionResultType]::ParameterName, 'Auto quit when time is up')
            [CompletionResult]::new('--quit', '--quit', [CompletionResultType]::ParameterName, 'Auto quit when time is up')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            break
        }
        'tclock;stopwatch' {
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            break
        }
        'tclock;countdown' {
            [CompletionResult]::new('-t', '-t', [CompletionResultType]::ParameterName, 'The target time to countdown to, eg. "2023-01-01", "20:00", "2022-12-25 20:00:00" or "2022-12-25T20:00:00-04:00"')
            [CompletionResult]::new('--time', '--time', [CompletionResultType]::ParameterName, 'The target time to countdown to, eg. "2023-01-01", "20:00", "2022-12-25 20:00:00" or "2022-12-25T20:00:00-04:00"')
            [CompletionResult]::new('-T', '-T ', [CompletionResultType]::ParameterName, 'Title or description for countdown show in header')
            [CompletionResult]::new('--title', '--title', [CompletionResultType]::ParameterName, 'Title or description for countdown show in header')
            [CompletionResult]::new('-c', '-c', [CompletionResultType]::ParameterName, 'Continue counting down after passing the target time')
            [CompletionResult]::new('--continue', '--continue', [CompletionResultType]::ParameterName, 'Continue counting down after passing the target time')
            [CompletionResult]::new('-r', '-r', [CompletionResultType]::ParameterName, 'Reverse the countdown, a.k.a. countup')
            [CompletionResult]::new('--reverse', '--reverse', [CompletionResultType]::ParameterName, 'Reverse the countdown, a.k.a. countup')
            [CompletionResult]::new('-m', '-m', [CompletionResultType]::ParameterName, 'Show fractional seconds')
            [CompletionResult]::new('--millis', '--millis', [CompletionResultType]::ParameterName, 'Show fractional seconds')
            [CompletionResult]::new('-h', '-h', [CompletionResultType]::ParameterName, 'Print help')
            [CompletionResult]::new('--help', '--help', [CompletionResultType]::ParameterName, 'Print help')
            break
        }
        'tclock;help' {
            [CompletionResult]::new('clock', 'clock', [CompletionResultType]::ParameterValue, 'The clock mode displays the current time, the default mode')
            [CompletionResult]::new('timer', 'timer', [CompletionResultType]::ParameterValue, 'The timer mode displays the remaining time until the timer is finished')
            [CompletionResult]::new('stopwatch', 'stopwatch', [CompletionResultType]::ParameterValue, 'The stopwatch mode displays the elapsed time since it was started')
            [CompletionResult]::new('countdown', 'countdown', [CompletionResultType]::ParameterValue, 'The countdown timer mode shows the duration to a specific time')
            [CompletionResult]::new('help', 'help', [CompletionResultType]::ParameterValue, 'Print this message or the help of the given subcommand(s)')
            break
        }
        'tclock;help;clock' {
            break
        }
        'tclock;help;timer' {
            break
        }
        'tclock;help;stopwatch' {
            break
        }
        'tclock;help;countdown' {
            break
        }
        'tclock;help;help' {
            break
        }
    })

    $completions.Where{ $_.CompletionText -like "$wordToComplete*" } |
        Sort-Object -Property ListItemText
}
