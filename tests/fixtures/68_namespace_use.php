<?php
require "67_models.php";
require "68_utils.php";

use App\Models\User;
use App\Utils\formatName;

$user = new User("Bob");
echo formatName($user->getName());
