# managed-by: so dev
import 'devutils/just/dev.just'
import? 'devutils/just/project.just'

default:
    @just --list
    @echo ""
    @just info
