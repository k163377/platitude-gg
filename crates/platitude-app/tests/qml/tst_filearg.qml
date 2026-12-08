import QtQuick
import QtTest
import "../../src/auto" as Automation

// A verb's file argument (`FileArg`): taken apart at its first colon as a row's key is, the bucket kept only where the
// head is a bucket's word — a path with a colon of its own opens in `unstaged`, whole.
TestCase {
    name: "FileArg"

    function test_a_bucket_word_names_the_bucket_and_the_rest_is_the_path() {
        compare(Automation.FileArg.read("staged:dir/a:b.txt"), { "bucket": "staged", "path": "dir/a:b.txt" })
        compare(Automation.FileArg.read("untracked:n.txt"), { "bucket": "untracked", "path": "n.txt" })
    }

    function test_a_path_with_no_bucket_word_opens_in_unstaged_whole() {
        compare(Automation.FileArg.read("dir/a:b.txt"), { "bucket": "unstaged", "path": "dir/a:b.txt" })
        compare(Automation.FileArg.read("b.txt"), { "bucket": "unstaged", "path": "b.txt" })
        compare(Automation.FileArg.read(":b.txt"), { "bucket": "unstaged", "path": ":b.txt" })
    }
}
