#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
"""Tests when htpc-screen.run closes the window of mpv."""
import importlib.machinery
import importlib.util
import signal
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent.parent / "components/jellyfin-mpv-shim/files/scripts/htpc-screen.run"
loader = importlib.machinery.SourceFileLoader("htpc_screen", str(SCRIPT))
htpc_screen = importlib.util.module_from_spec(importlib.util.spec_from_loader(loader.name, loader))
loader.exec_module(htpc_screen)


class CloseIdleWindowTest(unittest.TestCase):
    def sent(self, idle, window):
        screen = htpc_screen.Screen.__new__(htpc_screen.Screen)
        screen.state = {"idle-active": idle, "force-window": window, "vo-configured": window}
        commands = []
        screen.send = lambda *command, **_: commands.append(command)
        screen.log = lambda text: None
        screen.request_close(signal.SIGURG, None)
        screen.close_idle_window()
        self.assertFalse(screen.close_requested)
        return commands

    def test_only_an_idle_window_closes(self):
        self.assertEqual(self.sent(idle=True, window=True), [("keypress", "CLOSE_WIN")])
        self.assertEqual(self.sent(idle=False, window=True), [])
        self.assertEqual(self.sent(idle=True, window=False), [])

    def test_the_signal_is_harmless_without_a_handler(self):
        # An older copy of the script must survive a newer htpc-control.
        self.assertEqual(signal.getsignal(signal.SIGURG), signal.SIG_DFL)
        signal.raise_signal(signal.SIGURG)


if __name__ == "__main__":
    unittest.main()
