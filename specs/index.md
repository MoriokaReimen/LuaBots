---
okf_version: "0.3"
title: LuaBots specs
description: Requirements for LuaBots features and the app-wide contract. Use it to find what a feature must do.
---

# LuaBots specs

## Contract

The contract holds the rules that every feature must meet.
A feature spec overrides one of them only by saying so.

* [App-wide contract](contract.md) - Requirements that every LuaBots feature must follow.

## Features

Each feature has its own directory with a `requirement.md`.
Build them in the order listed: the game window runs the battle engine.

* [Battle](battle/requirement.md) - Run one match between 2 to 8 Lua-controlled robots without a window and print the result.
* [Game window](game-window/requirement.md) - The game the player runs, with a Welcome Page, the code editor and live matches against the built-in robots in a window.
