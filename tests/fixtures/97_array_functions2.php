<?php
// Test Batch 1: Array operations

// array_slice
$arr = [10, 20, 30, 40, 50];
$s1 = array_slice($arr, 1, 3);
echo count($s1);
echo $s1[0];
echo $s1[2];

// array_slice negative offset
$s2 = array_slice($arr, -2);
echo count($s2);
echo $s2[0];

// array_unique
$dup = [1, 2, 2, 3, 3, 3];
$u = array_unique($dup);
echo count($u);

// array_search
$idx = array_search(30, $arr);
echo $idx;
$not = array_search(99, $arr);
if ($not === false) { echo "notfound"; }

// array_key_exists
$assoc = ["name" => "Alice", "age" => 30];
echo array_key_exists("name", $assoc) ? "yes" : "no";
echo array_key_exists("foo", $assoc) ? "yes" : "no";

// array_combine
$keys = ["a", "b", "c"];
$vals = [1, 2, 3];
$combined = array_combine($keys, $vals);
echo $combined["a"];
echo $combined["c"];

// array_flip
$flipped = array_flip($combined);
echo $flipped[1];
echo $flipped[3];

// array_fill
$filled = array_fill(5, 3, "x");
echo count($filled);
echo $filled[5];
echo $filled[7];

// range
$r1 = range(1, 5);
echo count($r1);
echo $r1[0];
echo $r1[4];

// range with step
$r2 = range(0, 10, 3);
echo count($r2);
echo $r2[1];

// array_diff
$d1 = [1, 2, 3, 4, 5];
$d2 = [3, 4];
$diff = array_diff($d1, $d2);
echo count($diff);

// array_intersect
$inter = array_intersect($d1, $d2);
echo count($inter);

// sort
$to_sort = [3, 1, 4, 1, 5];
sort($to_sort);
echo $to_sort[0];
echo $to_sort[4];

// rsort
$to_rsort = [3, 1, 4, 1, 5];
rsort($to_rsort);
echo $to_rsort[0];
echo $to_rsort[4];

// ksort
$ks = ["banana" => 2, "apple" => 1, "cherry" => 3];
ksort($ks);
$ks_keys = array_keys($ks);
echo $ks_keys[0];

// usort
$us = [3, 1, 4, 1, 5];
usort($us, function($a, $b) { return $a - $b; });
echo $us[0];
echo $us[4];

// array_chunk
$ch = array_chunk([1, 2, 3, 4, 5], 2);
echo count($ch);
echo count($ch[0]);
echo count($ch[2]);

// array_pad
$padded = array_pad([1, 2, 3], 5, 0);
echo count($padded);
echo $padded[3];

// array_column
$records = [
    ["id" => 1, "name" => "Alice"],
    ["id" => 2, "name" => "Bob"],
    ["id" => 3, "name" => "Charlie"]
];
$names = array_column($records, "name");
echo $names[0];
echo $names[2];

// array_splice
$sp = [1, 2, 3, 4, 5];
$removed = array_splice($sp, 1, 2);
echo count($sp);
echo $sp[0];
echo $sp[1];
echo count($removed);
echo $removed[0];

echo "DONE";
