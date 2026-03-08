<?php
// Test Batch 4: Regex functions

// preg_match - basic match
echo preg_match("/hello/", "hello world");
echo "|";

// preg_match - no match
echo preg_match("/xyz/", "hello world");
echo "|";

// preg_match - case insensitive
echo preg_match("/HELLO/i", "hello world");
echo "|";

// preg_match with captures (returns 1/0, populates array in-place)
$matches = [];
$result = preg_match("/(\d+)-(\d+)/", "date 2024-03", $matches);
echo $result;
echo count($matches);
echo $matches[0];
echo $matches[1];
echo $matches[2];
echo "|";

// preg_match_all - count matches
echo preg_match_all("/\d+/", "a1b2c3");
echo "|";

// preg_match_all with captures
$m2 = preg_match_all("/(\w+)=(\w+)/", "a=1 b=2 c=3", 1);
echo count($m2);
echo "|";

// preg_replace - basic
echo preg_replace("/world/", "PHP", "hello world");
echo "|";

// preg_replace - with backreference
echo preg_replace("/(\w+)\s(\w+)/", '\2 \1', "hello world");
echo "|";

// preg_replace - case insensitive
echo preg_replace("/HELLO/i", "hi", "Hello World");
echo "|";

// preg_replace - digit removal
echo preg_replace("/\d/", "", "a1b2c3");
echo "|";

// preg_split - basic
$parts = preg_split("/[\s,]+/", "one, two, three");
echo count($parts);
echo $parts[0];
echo $parts[2];
echo "|";

// preg_split - with limit
$parts2 = preg_split("/:/", "a:b:c:d", 2);
echo count($parts2);
echo $parts2[0];
echo $parts2[1];

echo "|DONE";
