{
  clusters = [
    {
      service = "web";
      nodes = [
        "master-a"
        "node-b"
      ];
    }
  ];
  firewall = [
    {
      from = "master-a";
      to = "node-b";
      service = "web";
      port = "http";
    }
  ];
}
