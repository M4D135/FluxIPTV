// DockUpdate is started by the Windows application after it has verified
// the signed release. It never downloads anything or requests elevation.
package main

import (
	"archive/zip"
	"bufio"
	"crypto/sha256"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"strconv"
	"strings"
	"time"
)

const exe = "Dock IPTV.exe"

var invalid = errors.New("invalid package")

func unpack(stage, digest string, size int64) ([]string, error) {
	f, err := os.Open(filepath.Join(stage, "update.zip"))
	if err != nil {
		return nil, err
	}
	defer f.Close()
	h := sha256.New()
	n, err := io.Copy(h, f)
	if err != nil || fmt.Sprintf("%x", h.Sum(nil)) != digest {
		return nil, invalid
	}
	z, err := zip.NewReader(f, n)
	if err != nil || len(z.File) > 10000 || size <= 0 || size > 1536<<20 {
		return nil, invalid
	}
	dir := filepath.Join(stage, "new")
	if err = os.Mkdir(dir, 0700); err != nil {
		return nil, err
	}
	root, err := os.OpenRoot(dir)
	if err != nil {
		return nil, err
	}
	defer root.Close()
	var files []string
	seen := map[string]bool{}
	for _, member := range z.File {
		rel, ok := strings.CutPrefix(member.Name, "Dock IPTV/")
		name, err := filepath.Localize(rel)
		key := strings.ToLower(rel)
		if !ok || err != nil || strings.ContainsAny(rel, "\\:") || seen[key] || !member.Mode().IsRegular() || member.UncompressedSize64 > uint64(size) {
			return nil, invalid
		}
		seen[key] = true
		if err = root.MkdirAll(filepath.Dir(name), 0700); err != nil {
			return nil, err
		}
		out, err := root.OpenFile(name, os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0700)
		if err != nil {
			return nil, err
		}
		in, err := member.Open()
		if err != nil {
			out.Close()
			return nil, err
		}
		count, copyErr := io.Copy(out, io.LimitReader(in, int64(member.UncompressedSize64)+1))
		in.Close()
		if err = out.Close(); err != nil || copyErr != nil || uint64(count) != member.UncompressedSize64 {
			return nil, invalid
		}
		size -= count
		files = append(files, name)
	}
	if size != 0 || !seen["dock iptv.exe"] || !seen["resources/app.asar"] || !seen["resources/dockupdate.exe"] {
		return nil, invalid
	}
	return files, nil
}

func rename(from, to string) error {
	deadline := time.Now().Add(12 * time.Second)
	for {
		err := os.Rename(from, to)
		if err == nil || (!os.IsPermission(err) && !strings.Contains(err.Error(), "sharing violation")) || time.Now().After(deadline) {
			return err
		}
		time.Sleep(200 * time.Millisecond)
	}
}

// Keep unrelated files in place, including when the user has extracted the
// portable archive into a directory containing documents or playlists.
func replace(target, stage string, files []string, launch func() error) (bool, error) {
	type change struct {
		name             string
		saved, installed bool
	}
	var journal []change
	backup := filepath.Join(stage, "old")
	rollback := func(cause error) (bool, error) {
		restored := true
		for i := len(journal) - 1; i >= 0; i-- {
			c := journal[i]
			dest := filepath.Join(target, c.name)
			if c.installed && os.Remove(dest) != nil {
				restored = false
				continue
			}
			if c.saved && rename(filepath.Join(backup, c.name), dest) != nil {
				restored = false
			}
		}
		return restored, cause
	}
	for _, name := range files {
		dest := filepath.Join(target, name)
		old := filepath.Join(backup, name)
		for parent := filepath.Dir(dest); parent != target; parent = filepath.Dir(parent) {
			info, err := os.Lstat(parent)
			if err == nil && !info.IsDir() || err != nil && !os.IsNotExist(err) {
				return rollback(invalid)
			}
		}
		if err := os.MkdirAll(filepath.Dir(dest), 0700); err != nil {
			return rollback(err)
		}
		if err := os.MkdirAll(filepath.Dir(old), 0700); err != nil {
			return rollback(err)
		}
		c := change{name: name}
		if info, err := os.Lstat(dest); err == nil {
			if !info.Mode().IsRegular() {
				return rollback(invalid)
			}
			if err = rename(dest, old); err != nil {
				return rollback(err)
			}
			c.saved = true
		} else if !os.IsNotExist(err) {
			return rollback(err)
		}
		journal = append(journal, c)
		if err := rename(filepath.Join(stage, "new", name), dest); err != nil {
			return rollback(err)
		}
		journal[len(journal)-1].installed = true
	}
	if err := launch(); err != nil {
		return rollback(err)
	}
	return true, nil
}

func main() {
	if len(os.Args) != 6 {
		return
	}
	target, stage := filepath.Clean(os.Args[1]), filepath.Clean(os.Args[2])
	if !filepath.IsAbs(target) || filepath.Dir(target) != filepath.Dir(stage) || target == stage ||
		!strings.HasPrefix(filepath.Base(stage), ".dock-update-") {
		return
	}
	for _, p := range []string{target, stage} {
		if info, err := os.Lstat(p); err != nil || !info.IsDir() {
			return
		}
	}
	for _, file := range []string{exe, "resources/app.asar"} {
		if info, err := os.Lstat(filepath.Join(target, file)); err != nil || !info.Mode().IsRegular() {
			return
		}
	}
	size, err := strconv.ParseInt(os.Args[4], 10, 64)
	if err != nil {
		return
	}
	pid, err := strconv.Atoi(os.Args[5])
	if err != nil || pid <= 0 {
		return
	}
	parent, err := os.FindProcess(pid)
	if err != nil {
		return
	}
	files, err := unpack(stage, os.Args[3], size)
	if err != nil {
		return
	}
	fmt.Println("READY")
	if line, _ := bufio.NewReader(os.Stdin).ReadString('\n'); line != "INSTALL\n" {
		return
	}
	if _, err = parent.Wait(); err != nil {
		return
	}
	start := func(args ...string) error {
		cmd := exec.Command(filepath.Join(target, exe), args...)
		cmd.Dir = target
		return cmd.Start()
	}
	clean, err := replace(target, stage, files, func() error { return start() })
	if clean {
		os.RemoveAll(stage)
		if err != nil {
			_ = start("--update-rolled-back")
		}
	}
}
