//go:build linux && arm64 && g0blockread && !g0read && !g0prepare && !g0blockwrite

package main

const role = "block-read"
const blockRead = true
const serialFrameLimit = blockReadFrameLimit
