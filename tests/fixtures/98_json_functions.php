<?php
// Test Batch 2: JSON functions

// json_encode basics
echo json_encode(42);
echo "|";
echo json_encode("hello");
echo "|";
echo json_encode(true);
echo "|";
echo json_encode(null);
echo "|";

// json_encode array (sequential -> JSON array)
$arr = [1, 2, 3];
echo json_encode($arr);
echo "|";

// json_encode assoc array -> JSON object
$obj = ["name" => "Alice", "age" => 30];
echo json_encode($obj);
echo "|";

// json_encode nested
$nested = ["users" => [["id" => 1, "name" => "Bob"], ["id" => 2, "name" => "Carol"]]];
echo json_encode($nested);
echo "|";

// json_decode to assoc array
$json = '{"name":"Alice","age":30}';
$data = json_decode($json, true);
echo $data["name"];
echo $data["age"];
echo "|";

// json_decode array
$json2 = '[1,2,3]';
$arr2 = json_decode($json2, true);
echo count($arr2);
echo $arr2[1];
echo "|";

// json_decode nested
$json3 = '{"items":[10,20,30],"ok":true}';
$d = json_decode($json3, true);
echo count($d["items"]);
echo $d["items"][2];
if ($d["ok"]) { echo "yes"; }
echo "|";

// roundtrip
$original = ["x" => 1, "y" => [2, 3], "z" => "test"];
$encoded = json_encode($original);
$decoded = json_decode($encoded, true);
echo $decoded["x"];
echo $decoded["y"][0];
echo $decoded["z"];

echo "DONE";
