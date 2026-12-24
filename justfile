# Project recipes (checks, demo, ship). A personal devutils/just/dev.just is
# imported when present.
import? 'devutils/just/dev.just'
import 'devutils/just/project.just'

default:
    @just --list
