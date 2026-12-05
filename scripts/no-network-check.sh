#!/usr/bin/env bash

# Runs a command.
# Exits 3 if it used the network, otherwise with the command's own status.
set -u

sandbox_profile='(version 1) (allow default)'
sandbox_profile+=' (deny network* (with send-signal SIGKILL))'

case "$(uname -s)" in
Linux)
	trace=$(mktemp)
	strace -f -qq -e trace=socket,socketpair -o "$trace" "$@"
	status=$?
	if grep -E 'socket(pair)?\(AF_' "$trace" | grep -qv 'AF_UNIX'; then
		cat "$trace" >&2
		rm -f "$trace"
		echo "no-network-check: the command created a network socket." >&2
		exit 3
	fi
	rm -f "$trace"
	exit "$status"
	;;
Darwin)
	sandbox-exec -p "$sandbox_profile" "$@"
	status=$?
	if (( status == 137 )); then
		echo "no-network-check: the sandbox killed the command" \
			"for using the network." >&2
		exit 3
	fi
	exit "$status"
	;;
*)
	echo "no-network-check: unsupported OS $(uname -s)" >&2
	exit 2
	;;
esac
