resource "aws_security_group" "sandbox" {
  name        = "${local.name}-sandbox"
  description = "The sandbox of a team chat: nothing reaches in, and it reaches out on 443 and DNS only."
  vpc_id      = aws_vpc.cell.id
}

resource "aws_vpc_security_group_egress_rule" "sandbox_https" {
  security_group_id = aws_security_group.sandbox.id
  description       = "The gateway, the blob store and hosts the runner allows, all on 443"
  ip_protocol       = "tcp"
  from_port         = 443
  to_port           = 443
  cidr_ipv4         = "0.0.0.0/0"
}

resource "aws_vpc_security_group_egress_rule" "sandbox_dns_udp" {
  security_group_id = aws_security_group.sandbox.id
  description       = "The VPC resolver"
  ip_protocol       = "udp"
  from_port         = 53
  to_port           = 53
  cidr_ipv4         = var.vpc_cidr
}

resource "aws_vpc_security_group_egress_rule" "sandbox_dns_tcp" {
  security_group_id = aws_security_group.sandbox.id
  description       = "The VPC resolver"
  ip_protocol       = "tcp"
  from_port         = 53
  to_port           = 53
  cidr_ipv4         = var.vpc_cidr
}

resource "aws_launch_template" "sandbox" {
  name                                 = "${local.name}-sandbox"
  description                          = "What every sandbox instance shares. The EC2 provider adds the AMI, the instance type, the root disk, the subnet, the user data and the tags."
  update_default_version               = true
  vpc_security_group_ids               = [aws_security_group.sandbox.id]
  instance_initiated_shutdown_behavior = "stop"
  disable_api_termination              = false

  metadata_options {
    http_endpoint               = "enabled"
    http_tokens                 = "required"
    http_put_response_hop_limit = 1
    instance_metadata_tags      = "disabled"
  }

  monitoring {
    enabled = false
  }
}
