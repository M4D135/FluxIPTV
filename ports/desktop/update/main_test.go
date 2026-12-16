package main

import (
	"archive/zip"
	"crypto/sha256"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"testing"
)

func sample(t *testing.T, extra string) (string, string, int64) {
	t.Helper()
	stage := t.TempDir()
	f, err := os.Create(filepath.Join(stage, "update.zip"))
	if err != nil {
		t.Fatal(err)
	}
	z := zip.NewWriter(f)
	names := []string{"Dock IPTV/Dock IPTV.exe", "Dock IPTV/resources/app.asar", "Dock IPTV/resources/DockUpdate.exe"}
	if extra != "" {
		names = append(names, extra)
	}
	for _, name := range names {
		member, err := z.Create(name)
		if err != nil {
			t.Fatal(err)
		}
		if _, err = member.Write([]byte("new")); err != nil {
			t.Fatal(err)
		}
	}
	if err = z.Close(); err != nil {
		t.Fatal(err)
	}
	if err = f.Close(); err != nil {
		t.Fatal(err)
	}
	data, err := os.ReadFile(f.Name())
	if err != nil {
		t.Fatal(err)
	}
	return stage, fmt.Sprintf("%x", sha256.Sum256(data)), int64(3 * len(names))
}

func TestArchive(t *testing.T) {
	for _, name := range []string{"other/app", "Dock IPTV/../bad", "Dock IPTV/a\\b", "Dock IPTV/a:b", "Dock IPTV/DOCK IPTV.EXE"} {
		stage, digest, size := sample(t, name)
		if _, err := unpack(stage, digest, size); err == nil {
			t.Fatal(name)
		}
	}
	stage, digest, size := sample(t, "")
	if _, err := unpack(stage, "wrong", size); err == nil {
		t.Fatal("digest")
	}
	if _, err := unpack(stage, digest, size-1); err == nil {
		t.Fatal("size")
	}
}
func TestReplace(t *testing.T) {
	for _, fail := range []bool{false, true} {
		target := t.TempDir()
		stage, digest, size := sample(t, "")
		files, err := unpack(stage, digest, size)
		if err != nil {
			t.Fatal(err)
		}
		for _, name := range []string{exe, "personal.m3u"} {
			if err = os.WriteFile(filepath.Join(target, name), []byte("original"), 0600); err != nil {
				t.Fatal(err)
			}
		}
		clean, err := replace(target, stage, files, func() error {
			if fail {
				return errors.New("launch failed")
			}
			return nil
		})
		if !clean || (err != nil) != fail {
			t.Fatal(err)
		}
		read := func(name string) string { b, _ := os.ReadFile(filepath.Join(target, name)); return string(b) }
		if read("personal.m3u") != "original" {
			t.Fatal("document changed")
		}
		if fail && (read(exe) != "original" || read("resources/app.asar") != "") {
			t.Fatal("rollback")
		}
		if !fail && (read(exe) != "new" || read("resources/app.asar") != "new") {
			t.Fatal("install")
		}
	}
}
