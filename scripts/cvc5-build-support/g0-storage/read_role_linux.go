//go:build linux && arm64 && g0read && !g0blockread && !g0prepare && !g0blockwrite

package main

const role = "read"
const blockRead = false
const serialFrameLimit = storageFrameLimit
